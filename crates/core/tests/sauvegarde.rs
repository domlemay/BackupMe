//! Parcours complet avec le vrai restic : créer, sauvegarder, restaurer.
//! Exige `BACKUPME_RESTIC` : voir scripts/fetch-restic.mjs.

use backupme_core::{
    alerts::{alerts, Alert},
    backups::{Backup, Backups, Error, Format, Launch, NewBackup, Outcome, Secrets},
    copies::When,
    journal::{Action, Entry, State},
    preparation::Preparation,
    restic::{default_binary, Restic},
    selection::Selection,
    settings::{Keep, Options, Preferences},
    vault::{new_recovery_key, ItemState, Place},
};
use std::{
    collections::{BTreeMap, HashMap},
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
};

#[path = "sauvegarde/lisible.rs"]
mod lisible;

const PASSWORD: &str = "une bonne phrase été";
static GO: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Default)]
struct Memory(Arc<Mutex<HashMap<String, String>>>);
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

struct Lab {
    _dir: tempfile::TempDir,
    root: PathBuf,
    app: Backups,
    keys: Memory,
    recovery: String,
}

impl Lab {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(dir.path()).unwrap();
        let keys = Memory::default();
        Lab {
            app: app(&root.join("reglages"), keys.clone()),
            keys,
            recovery: new_recovery_key().unwrap(),
            _dir: dir,
            root,
        }
    }

    fn at(&self, p: &str) -> PathBuf {
        p.split('/').fold(self.root.clone(), |a, b| a.join(b))
    }

    fn write(&self, p: &str, content: &[u8]) {
        let p = self.at(p);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, content).unwrap();
    }

    fn create(&self, rules: &[(&str, bool)]) -> Backup {
        self.app
            .create(self.draft(rules), PASSWORD, &self.recovery, "")
            .unwrap()
    }

    fn history(&self) -> Vec<Entry> {
        self.app.history().unwrap()
    }

    fn draft(&self, rules: &[(&str, bool)]) -> NewBackup {
        NewBackup {
            server: None,
            format: Format::Vault,
            name: "Projets clients".into(),
            selection: Selection {
                rules: rules.iter().map(|(p, on)| (self.at(p), *on)).collect(),
                skip_temporary: true,
                skip_names: vec!["*.iso".into()],
            },
            destination: self.at("disque"),
            options: Options::default(),
        }
    }

    fn run(&self, b: &Backup) -> backupme_core::backups::Run {
        self.app
            .run(&b.id, Launch::default(), &GO, &mut |_| {})
            .unwrap()
    }
}

fn app(dir: &Path, keys: Memory) -> Backups {
    Backups::new(
        dir.to_owned(),
        None,
        Restic::new(default_binary()),
        Box::new(keys),
    )
}

fn noise(n: usize) -> Vec<u8> {
    let mut v = vec![0; n];
    getrandom::fill(&mut v).unwrap();
    v
}

/// Chaque fichier et dossier, avec son contenu.
fn tree(root: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<PathBuf, Option<Vec<u8>>>) {
        for e in fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            let key = p.strip_prefix(root).unwrap().to_owned();
            if p.is_dir() {
                out.insert(key, None);
                walk(root, &p, out);
            } else {
                out.insert(key, Some(fs::read(&p).unwrap()));
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

#[test]
#[ignore = "demande le programme restic"]
fn restic_keeps_exactly_what_was_checked() {
    let l = Lab::new();
    for (f, n) in [
        ("moi/Documents/garde.txt", 10),
        ("moi/Documents/$prix [2026].txt", 20),
        ("moi/Documents/brouillon.TMP", 1000),
        ("moi/Documents/~$rapport.docx", 1000),
        ("moi/Documents/image.ISO", 1000),
        ("moi/Documents/[a]/non.txt", 1000),
        ("moi/Documents/[a]/b/oui.txt", 30),
        ("moi/Documents/[a]/b/c/non.txt", 1000),
        ("moi/Documents/$HOME/non.txt", 1000),
        ("moi/Documents/a/lettre.txt", 40),
        ("moi/Images/seule.jpg", 50),
        ("moi/Images/autre.jpg", 1000),
    ] {
        l.write(f, &vec![7; n]);
    }
    let b = l.create(&[
        ("moi/Documents", true),
        ("moi/Documents/[a]", false),
        ("moi/Documents/[a]/b", true),
        ("moi/Documents/[a]/b/c", false),
        ("moi/Documents/$HOME", false),
        ("moi/Images/seule.jpg", true),
    ]);
    let size = l.app.measure(&b.selection, &GO).unwrap();
    let run = l.run(&b);
    assert_eq!(run.outcome, Outcome::Success);
    // L'écran et restic doivent compter la même chose.
    assert_eq!((size.files, size.bytes), (5, 150));
    assert_eq!((run.files, run.bytes), (5, 150));

    // Un nouveau fichier est inclus sans rien changer aux réglages.
    l.write("moi/Documents/nouveau.txt", b"nouveau");
    assert_eq!(l.run(&b).files, 6);
}

#[test]
#[ignore = "demande le programme restic"]
fn another_computer_restores_with_the_recovery_key_alone() {
    let l = Lab::new();
    l.write(
        "moi/Projets/été/reçu n° 1.txt",
        "Noël, œuvre, 日本語".as_bytes(),
    );
    l.write("moi/Projets/gros.bin", &noise(3_000_000));
    l.write("moi/Projets/vide.txt", b"");
    fs::create_dir_all(l.at("moi/Projets/dossier vide")).unwrap();
    let b = l.create(&[("moi/Projets", true)]);
    l.run(&b);
    let expected = tree(&l.at("moi/Projets"));

    // L'ordinateur est perdu : ni fichiers, ni réglages, ni trousseau.
    fs::remove_dir_all(l.at("moi")).unwrap();
    fs::remove_dir_all(l.at("reglages")).unwrap();
    fs::rename(l.at("disque"), l.at("disque branché ailleurs")).unwrap();
    let other = app(&l.at("autre"), Memory::default());
    let folder = l.at("disque branché ailleurs/Projets clients");
    assert!(folder.join("LISEZ-MOI.txt").is_file());
    assert_eq!(
        other
            .open_folder(&folder, None, "mauvais mot de passe")
            .unwrap_err(),
        Error::WrongPassword
    );
    let typed = l.recovery.to_lowercase().replace('-', " ");
    let vault = other.open_folder(&folder, None, &typed).unwrap();
    let v = &vault.versions().unwrap()[0];
    let root = vault.browse(v, "").unwrap();
    assert_eq!((root.len(), root[0].name.as_str()), (1, "Projets"));
    assert_eq!(root[0].state, ItemState::Unknown);
    assert!(vault
        .restore(v, &[], &Place::Beside, "restauré", &GO, &mut |_| {})
        .is_err());
    let place = Place::Folder(l.at("recupere"));
    let done = vault
        .restore(v, &[], &place, "restauré", &GO, &mut |_| {})
        .unwrap();
    assert_eq!(done.problems.count, 0, "{done:?}");
    assert_eq!(done.paths, [l.at("recupere/Projets")]);
    assert_eq!(tree(&l.at("recupere/Projets")), expected);
    assert_eq!(fs::read_dir(l.at("recupere")).unwrap().count(), 1);
}

#[test]
#[ignore = "demande le programme restic"]
fn restoring_never_replaces_without_being_asked() {
    let l = Lab::new();
    l.write("moi/Contrats/bail.txt", b"version 1");
    l.write("moi/Contrats/autre.txt", b"intact");
    let b = l.create(&[("moi/Contrats", true)]);
    l.run(&b);
    l.write("moi/Contrats/bail.txt", b"version 2 plus longue");
    fs::remove_file(l.at("moi/Contrats/autre.txt")).unwrap();
    l.run(&b);

    let vault = l.app.known_vault(&b.id).unwrap();
    let versions = vault.versions().unwrap();
    assert_eq!(versions.len(), 2);
    let old = &versions[1];
    let folder = vault.browse(old, "").unwrap()[0].path.clone();
    let items = vault.browse(old, &folder).unwrap();
    let state = |n: &str| items.iter().find(|i| i.name == n).unwrap().state;
    assert_eq!(state("bail.txt"), ItemState::Changed);
    assert_eq!(state("autre.txt"), ItemState::Missing);

    let all: Vec<String> = items.iter().map(|i| i.path.clone()).collect();
    let restore = |place| {
        l.app
            .unlock(&b.id, PASSWORD)
            .unwrap()
            .restore(old, &all, &place, "restauré", &GO, &mut |_| {})
            .unwrap()
    };
    restore(Place::Beside);
    let read = |p: &str| fs::read_to_string(l.at(p)).unwrap();
    assert_eq!(read("moi/Contrats/bail.txt"), "version 2 plus longue");
    assert_eq!(read("moi/Contrats/bail (restauré).txt"), "version 1");
    assert_eq!(read("moi/Contrats/autre.txt"), "intact");
    restore(Place::Replace);
    assert_eq!(read("moi/Contrats/bail.txt"), "version 1");
    assert_eq!(fs::read_dir(l.at("moi/Contrats")).unwrap().count(), 3);

    // Un dossier entier : ce qui a été ajouté depuis reste là.
    l.write("moi/Contrats/bail.txt", b"version 3");
    l.write("moi/Contrats/nouveau.txt", b"ajout");
    let whole = |place| {
        let vault = l.app.known_vault(&b.id).unwrap();
        vault.restore(old, &[], &place, "abîmé", &GO, &mut |_| {})
    };
    whole(Place::Replace).unwrap();
    assert_eq!(read("moi/Contrats/bail.txt"), "version 1");
    assert_eq!(read("moi/Contrats/nouveau.txt"), "ajout");

    // Une sauvegarde abîmée ne détruit pas l'original.
    l.write("moi/Contrats/bail.txt", b"version 4");
    for p in tree(&b.vault_path().join("data")).into_iter() {
        if let (path, Some(content)) = p {
            let path = b.vault_path().join("data").join(path);
            fs::remove_file(&path).unwrap();
            fs::write(&path, noise(content.len())).unwrap();
        }
    }
    if let Ok(r) = whole(Place::Replace) {
        assert!(r.problems.count > 0);
    }
    assert_eq!(read("moi/Contrats/bail.txt"), "version 4");
}

#[test]
#[ignore = "demande le programme restic"]
fn a_copy_keeps_what_the_original_lost() {
    for format in [Format::Vault, Format::Plain] {
        let l = Lab::new();
        l.write("moi/a.bin", &noise(300_000));
        let first = fs::read(l.at("moi/a.bin")).unwrap();
        let mut draft = l.draft(&[("moi", true)]);
        draft.format = format;
        let b = l.app.create(draft, PASSWORD, &l.recovery, "").unwrap();
        fs::create_dir_all(l.at("autre")).unwrap();
        l.app
            .add_copy(&b.id, &l.at("autre"), None, "", When::Backup)
            .unwrap();
        l.run(&b);
        l.write("moi/a.bin", &noise(300_001));
        l.run(&b);

        // L'ancien contenu disparaît du disque principal.
        let data = match format {
            Format::Vault => b.vault_path().join("data"),
            Format::Plain => b.folder.join("Anciennes versions"),
        };
        let mut old = tree(&data).into_iter().filter(|(_, c)| {
            c.as_ref()
                .is_some_and(|c| (300_000..301_000).contains(&c.len()))
        });
        let (gone, _) = match format {
            // Le paquet du premier passage est le plus ancien.
            Format::Vault => old
                .min_by_key(|(p, _)| fs::metadata(data.join(p)).unwrap().modified().unwrap())
                .unwrap(),
            Format::Plain => old.next_back().unwrap(),
        };
        fs::remove_file(data.join(gone)).unwrap();
        l.write("moi/b.bin", b"nouveau");
        l.run(&b);

        let copy = l.app.get(&b.id).unwrap().copies[0].clone();
        assert!(copy.error.is_none(), "{:?}", copy.error);
        let vault = l.app.open_folder(&copy.folder, None, PASSWORD).unwrap();
        let versions = vault.versions().unwrap();
        assert_eq!(versions.len(), 3);
        fs::create_dir_all(l.at("rendu")).unwrap();
        vault
            .restore(
                &versions[2],
                &[],
                &Place::Folder(l.at("rendu")),
                "x",
                &GO,
                &mut |_| {},
            )
            .unwrap();
        let back = tree(&l.at("rendu"));
        assert!(back.values().flatten().any(|c| *c == first), "{format:?}");
        // L'original, lui, est signalé dès le contrôle suivant.
        let main = l.app.known_vault(&b.id).unwrap();
        assert!(main.check().is_err());
    }
}

#[test]
#[ignore = "demande le programme restic"]
fn an_interrupted_backup_leaves_a_healthy_vault() {
    let l = Lab::new();
    l.write("moi/a/1.txt", b"premier");
    let b = l.create(&[("moi/a", true)]);
    l.run(&b);
    for i in 0..12 {
        l.write(&format!("moi/a/gros{i}.bin"), &noise(25_000_000));
    }
    // Arrêt brutal de restic pendant l'écriture, comme lors d'une coupure.
    let cancel = AtomicBool::new(false);
    let vault_data = b.vault_path().join("data");
    let before = tree(&vault_data).values().flatten().count();
    let result = std::thread::scope(|s| {
        s.spawn(|| {
            for _ in 0..3000 {
                let now = tree_count(&vault_data);
                if now > before + 1 {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            cancel.store(true, Ordering::Relaxed);
        });
        l.app.run(&b.id, Launch::default(), &cancel, &mut |_| {})
    });
    assert_eq!(result.unwrap_err(), Error::Cancelled);
    assert_eq!(
        l.app.get(&b.id).unwrap().runs[0].outcome,
        Outcome::Cancelled
    );

    let run = l.run(&b);
    assert_eq!((run.outcome, run.files), (Outcome::Success, 13));
    let vault = l.app.unlock(&b.id, &l.recovery).unwrap();
    vault.check().unwrap();
    let versions = vault.versions().unwrap();
    assert_eq!(versions.len(), 2);
    let place = Place::Folder(l.at("recupere"));
    vault
        .restore(&versions[0], &[], &place, "restauré", &GO, &mut |_| {})
        .unwrap();
    assert!(tree(&l.at("recupere/a")) == tree(&l.at("moi/a")));
}

fn tree_count(dir: &Path) -> usize {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .map(|e| {
            if e.path().is_dir() {
                tree_count(&e.path())
            } else {
                1
            }
        })
        .sum()
}

#[test]
#[ignore = "demande le programme restic"]
fn refusals_are_clear_and_leave_nothing_behind() {
    let l = Lab::new();
    l.write("moi/a/1.txt", b"x");
    let make = |d: NewBackup, p: &str| l.app.create(d, p, &l.recovery, "").unwrap_err();
    assert_eq!(
        make(l.draft(&[("moi/a", true)]), "court"),
        Error::PasswordTooShort
    );
    assert_eq!(make(l.draft(&[]), PASSWORD), Error::NothingSelected);
    l.write("disque/Projets clients/photo.jpg", b"existant");
    assert_eq!(
        make(l.draft(&[("moi/a", true)]), PASSWORD),
        Error::DestinationInUse
    );
    assert!(l.at("disque/Projets clients/photo.jpg").is_file());
    fs::remove_dir_all(l.at("disque")).unwrap();

    let b = l.create(&[("moi", true), ("disque", true)]);
    assert_eq!(
        make(l.draft(&[("moi/a", true)]), PASSWORD),
        Error::NameTaken
    );
    // Le coffre, placé dans un dossier coché, ne se sauvegarde pas lui-même.
    assert_eq!(l.run(&b).files, 1);
    let settings = fs::read_to_string(l.at("reglages/sauvegardes.json")).unwrap();
    let key = l.keys.get(&b.id).unwrap();
    for secret in [PASSWORD, &l.recovery, &key] {
        assert!(!settings.contains(secret));
    }

    // Trousseau vidé : le mot de passe suffit, puis n'est plus demandé.
    l.keys.delete(&b.id);
    let run = |p| {
        l.app.run(
            &b.id,
            Launch {
                password: p,
                ..Launch::default()
            },
            &GO,
            &mut |_| {},
        )
    };
    assert_eq!(run(None).unwrap_err(), Error::KeyMissing);
    assert_eq!(
        run(Some("mauvais mot de passe")).unwrap_err(),
        Error::WrongPassword
    );
    run(Some(PASSWORD)).unwrap();
    run(None).unwrap();

    fs::rename(l.at("moi"), l.at("ailleurs")).unwrap();
    let partial = run(None).unwrap();
    assert_eq!(
        (partial.outcome, partial.problems.count),
        (Outcome::Incomplete, 1)
    );

    assert_eq!(
        l.app.forget(&b.id, "mauvais mot de passe"),
        Err(Error::WrongPassword)
    );
    l.app.forget(&b.id, PASSWORD).unwrap();
    assert!(l.app.list().unwrap().is_empty());
    // Ni secret ni tentative sans effet dans l'historique.
    let history = fs::read_to_string(l.at("reglages/historique.jsonl")).unwrap();
    for secret in [PASSWORD, &l.recovery, &key] {
        assert!(!history.contains(secret));
    }
    let seen: Vec<_> = l.history().iter().map(|e| (e.action, e.state)).collect();
    assert_eq!(
        seen,
        [
            (Action::Remove, State::Success),
            (Action::Backup, State::Incomplete),
            (Action::Backup, State::Success),
            (Action::Backup, State::Success),
            (Action::Trial, State::Success),
            (Action::Check, State::Success),
            (Action::Backup, State::Success),
            (Action::Create, State::Success),
        ]
    );
    assert!(
        b.vault_path().join("config").is_file(),
        "le coffre reste sur le disque"
    );
    // Aucune liste ni clé temporaire oubliée.
    let left: Vec<_> = fs::read_dir(l.at("reglages/travail"))
        .unwrap()
        .flatten()
        .collect();
    assert!(left.iter().all(|e| e.file_name() == "cache"), "{left:?}");
}

#[test]
#[ignore = "demande le programme restic"]
fn keeps_only_the_versions_asked_for() {
    let l = Lab::new();
    l.write("moi/a.txt", b"un");
    let b = l.create(&[("moi", true)]);
    let count = || l.app.known_vault(&b.id).unwrap().versions().unwrap().len();
    l.run(&b);
    l.write("moi/a.txt", b"deux");
    l.run(&b);
    assert_eq!(count(), 2, "sans choix, tout est gardé");

    let mut options = Options {
        keep: Keep::History,
        ..Options::default()
    };
    l.app.update_options(&b.id, options).unwrap();
    l.run(&b);
    assert_eq!(count(), 3, "les versions du jour restent toutes");

    options.keep = Keep::Last;
    options.reserve = 5_000_000;
    l.app.update_options(&b.id, options).unwrap();
    // Une version incomplète ne chasse pas la dernière qui est complète.
    l.write("autre/b.txt", b"b");
    let selection = |paths: &[&str]| Selection {
        rules: paths.iter().map(|p| (l.at(p), true)).collect(),
        ..Selection::default()
    };
    l.app
        .update_selection(&b.id, selection(&["moi", "absent"]))
        .unwrap();
    assert_eq!(l.run(&b).outcome, Outcome::Incomplete);
    assert_eq!(count(), 4);
    l.app.update_selection(&b.id, selection(&["moi"])).unwrap();
    assert_eq!(l.run(&b).outcome, Outcome::Success);
    assert_eq!(count(), 1);
    let clean = &l.history()[0];
    assert_eq!((clean.action, clean.removed), (Action::Clean, 4));
    // Sans journal, les exécutions gardées dans les réglages restent visibles.
    fs::remove_file(l.at("reglages/historique.jsonl")).unwrap();
    let old = l.history();
    assert_eq!(old.len(), 5);
    assert_eq!((old[1].state, old[1].missing), (State::Incomplete, 1));
    let kept = l.app.get(&b.id).unwrap();
    assert_eq!(kept.space().unwrap().reserved, 5_000_000);
    // Contrôlé une fois : le suivant attend une semaine.
    assert_eq!((kept.check_part, kept.damaged), (1, false));
    assert!(kept.checked.is_some());

    options.reserve = 0;
    l.app.update_options(&b.id, options).unwrap();
    assert_eq!(l.app.get(&b.id).unwrap().space().unwrap().reserved, 0);
}

/// Un fichier creux annonce une taille énorme sans occuper le disque. Windows
/// lui réserverait vraiment la place.
#[cfg(unix)]
#[test]
#[ignore = "demande le programme restic"]
fn makes_room_only_when_allowed_and_keeps_recent_versions() {
    let l = Lab::new();
    l.write("moi/a.txt", b"un");
    let b = l.create(&[("moi", true)]);
    for n in 0..7 {
        l.write("moi/a.txt", format!("{n}").as_bytes());
        l.run(&b);
    }
    let versions = || l.app.known_vault(&b.id).unwrap().versions().unwrap();
    let recent: Vec<_> = versions()[..5].iter().map(|v| v.id.clone()).collect();
    fs::File::create(l.at("moi/enorme"))
        .unwrap()
        .set_len(8 << 40)
        .unwrap();
    let fails = || {
        let e = l
            .app
            .run(&b.id, Launch::default(), &GO, &mut |_| {})
            .unwrap_err();
        assert!(matches!(e, Error::NotEnoughSpace { .. }), "{e:?}");
    };
    fails();
    assert_eq!(versions().len(), 7, "rien n'est effacé sans accord");
    let options = Options {
        when_full: backupme_core::settings::WhenFull::MakeRoom,
        ..Options::default()
    };
    l.app.update_options(&b.id, options).unwrap();
    fails();
    let left: Vec<_> = versions().iter().map(|v| v.id.clone()).collect();
    assert_eq!(left, recent);
    let last = l.app.get(&b.id).unwrap().runs[0].clone();
    assert_eq!(last.outcome, Outcome::Failed);
    assert!(matches!(last.error, Some(Error::NotEnoughSpace { .. })));
}

#[test]
#[ignore = "demande le programme restic"]
fn scheduled_runs_wait_retry_and_report_damage() {
    let l = Lab::new();
    l.write("moi/a.bin", &noise(300_000));
    let b = l.create(&[("moi", true)]);
    let auto = || {
        let launch = Launch {
            scheduled: true,
            ..Launch::default()
        };
        l.app.run(&b.id, launch, &GO, &mut |_| {})
    };
    let mut p = Preferences {
        wait_on_battery: false,
        paused_until: Some(jiff::Timestamp::MAX),
        ..Preferences::default()
    };
    l.app.set_preferences(p.clone()).unwrap();
    assert_eq!(auto().unwrap_err(), Error::Deferred);
    p.paused_until = None;
    l.app.set_preferences(p).unwrap();
    let mut options = Options {
        paused: true,
        ..Options::default()
    };
    l.app.update_options(&b.id, options).unwrap();
    assert_eq!(auto().unwrap_err(), Error::Deferred);
    options.paused = false;
    l.app.update_options(&b.id, options).unwrap();

    let busy = fs::File::create(l.at("reglages/travail.verrou")).unwrap();
    busy.lock().unwrap();
    assert_eq!(auto().unwrap_err(), Error::Busy);
    drop(busy);
    assert!(l.app.get(&b.id).unwrap().runs.is_empty());

    auto().unwrap();
    // Disque débranché : un seul échec noté, même après plusieurs essais.
    fs::rename(l.at("disque"), l.at("debranche")).unwrap();
    for _ in 0..3 {
        assert_eq!(auto().unwrap_err(), Error::VaultMissing);
    }
    let runs = l.app.get(&b.id).unwrap().runs;
    assert!(runs[0].scheduled);
    assert_eq!(runs[0].error, Some(Error::VaultMissing));
    assert!(runs.len() <= 3, "{} lignes", runs.len());
    fs::rename(l.at("debranche"), l.at("disque")).unwrap();

    // Un morceau du coffre disparaît : le contrôle suivant le dit.
    for d in fs::read_dir(b.vault_path().join("data")).unwrap() {
        for f in fs::read_dir(d.unwrap().path()).unwrap() {
            fs::remove_file(f.unwrap().path()).unwrap();
        }
    }
    let file = l.at("reglages/sauvegardes.json");
    let mut json: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    json["backups"][0]["checked"] = serde_json::Value::Null;
    fs::write(&file, json.to_string()).unwrap();
    auto().unwrap();
    assert!(l.app.get(&b.id).unwrap().damaged);
}

#[test]
#[ignore = "demande le programme restic"]
fn copies_open_alone_and_never_replace_something_else() {
    let l = Lab::new();
    l.write("moi/a.txt", b"un");
    let b = l.create(&[("moi", true)]);
    for d in ["autre", "archives", "usb"] {
        fs::create_dir_all(l.at(d)).unwrap();
    }
    let month = When::Month { keep: 2 };
    l.app
        .add_copy(&b.id, &l.at("autre"), None, "", When::Backup)
        .unwrap();
    l.app
        .add_copy(&b.id, &l.at("archives/BackupMe"), None, "", month)
        .unwrap();
    let twice = l
        .app
        .add_copy(&b.id, &l.at("autre"), None, "", When::Backup);
    assert_eq!(twice, Err(Error::DestinationInUse));
    assert!(l
        .app
        .add_copy(&b.id, &l.at("absent/BackupMe"), None, "", month)
        .is_err());

    // Deux vieux mois : le plus ancien laisse sa place.
    let months = l.at("archives/BackupMe/Projets clients, archives");
    l.run(&b);
    let names = || -> Vec<String> {
        let mut v: Vec<_> = fs::read_dir(&months)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .filter(|n| n.starts_with("20"))
            .collect();
        v.sort();
        v
    };
    let current = names().remove(0);
    fs::rename(months.join(&current), months.join("2020-01")).unwrap();
    l.write("moi/a.txt", b"deux");
    l.run(&b);
    fs::rename(months.join(&current), months.join("2020-02")).unwrap();
    l.run(&b);
    assert_eq!(names(), ["2020-02".to_owned(), current]);

    // Le disque principal est perdu : chaque copie s'ouvre et rend la version.
    let quick = |to: &str| {
        l.app
            .quick_copy(&b.id, &l.at(to), true, &GO, &mut |_, _| {})
    };
    quick("usb").unwrap();
    quick("usb").unwrap();
    l.write("usb2/Projets clients/photo.jpg", b"x");
    assert_eq!(quick("usb2"), Err(Error::DestinationInUse));
    assert!(quick("absent/BackupMe").is_err());
    assert!(!l.at("absent").exists());
    let expect = [("autre/Projets clients", 3), ("usb/Projets clients", 3)];
    for (folder, count) in expect {
        for key in [PASSWORD, &l.recovery] {
            let v = l.app.open_folder(&l.at(folder), None, key).unwrap();
            assert_eq!(v.versions().unwrap().len(), count);
            v.check().unwrap();
        }
    }

    // Copie débranchée : la sauvegarde réussit, mais le dit. Rien n'est recréé.
    fs::rename(l.at("autre"), l.at("range")).unwrap();
    assert_eq!(l.run(&b).outcome, Outcome::Success);
    assert!(!l.at("autre").exists());
    let c = &l.app.get(&b.id).unwrap().copies[0];
    assert_eq!(c.error, Some(Error::VaultMissing));
    fs::rename(l.at("range"), l.at("autre")).unwrap();
    l.run(&b);
    let c = l.app.get(&b.id).unwrap().copies.remove(0);
    assert_eq!(c.error, None);
    l.app.remove_copy(&b.id, &c.id).unwrap();
    assert!(c.folder.join("coffre/config").is_file());
}

#[test]
#[ignore = "demande le programme restic"]
fn settings_travel_without_secrets_and_arrive_paused() {
    let l = Lab::new();
    l.write("Documents/a.txt", b"bonjour");
    let b = l.create(&[("Documents", true)]);
    l.run(&b);
    let command = Preparation::Command {
        before: "cd .".into(),
        after: String::new(),
    };
    l.app.add_preparation(&b.id, command).unwrap();
    let text = l.app.export().unwrap();
    assert!(!text.contains(PASSWORD) && !text.contains(&l.recovery));
    assert!(l.keys.0.lock().unwrap().values().all(|k| !text.contains(k)));

    let keys = Memory::default();
    let other = app(&l.at("autre"), keys);
    let done = other.import(&text).unwrap();
    assert_eq!((done.added.len(), done.commands), (1, 1));
    let got = other.get(&b.id).unwrap();
    assert!(got.options.paused && got.runs.is_empty() && got.preparations.is_empty());
    assert_eq!((got.folder, got.selection), (b.folder, b.selection));
    // Le coffre redemande son mot de passe.
    assert!(matches!(other.known_vault(&b.id), Err(Error::KeyMissing)));

    // Une deuxième fois, rien ne change.
    let again = other.import(&text).unwrap();
    assert_eq!((again.added.len(), again.known.len()), (0, 1));

    // Un identifiant qui sortirait du dossier des réglages est refusé.
    let bad = text
        .replace(&b.id, "../../ailleurs")
        .replace(&b.name, "Autre nom");
    assert_eq!(other.import(&bad).unwrap().refused.len(), 1);
    assert_eq!(other.import("{}"), Err(Error::InvalidSettings));
}

#[test]
#[ignore = "demande le programme restic"]
fn finds_a_file_in_every_version() {
    for format in [Format::Vault, Format::Plain] {
        let l = Lab::new();
        l.write("moi/Comptes/Budget été.txt", b"un");
        l.write("moi/Budget/autre.txt", b"x");
        l.write("moi/prix [1]$.txt", b"x");
        let mut draft = l.draft(&[("moi", true)]);
        draft.format = format;
        let b = l.app.create(draft, PASSWORD, &l.recovery, "").unwrap();
        l.run(&b);
        l.run(&b);
        l.write("moi/Comptes/Budget été.txt", b"deux mots");
        l.run(&b);
        fs::remove_file(l.at("moi/Comptes/Budget été.txt")).unwrap();
        l.run(&b);

        let vault = l.app.known_vault(&b.id).unwrap();
        let versions = vault.versions().unwrap();
        let find = |t: &str| vault.search(t, &GO).unwrap().found;
        let found = find("BUDGET");
        // Le contenu du dossier trouvé n'est pas une réponse.
        let seen: Vec<_> = found
            .iter()
            .map(|m| (m.name.as_str(), m.size, m.count, m.state))
            .collect();
        assert_eq!(
            seen,
            [
                ("Budget", 0, 4, ItemState::Unknown),
                ("Budget été.txt", 9, 1, ItemState::Missing),
                ("Budget été.txt", 2, 2, ItemState::Missing),
            ]
        );
        assert_eq!(found[1].version, versions[1].id);
        assert_eq!(found[2].version, versions[2].id);
        // Ce qui est trouvé se restaure tel quel.
        let paths = [found[1].path.clone()];
        vault
            .restore(&versions[1], &paths, &Place::Beside, "x", &GO, &mut |_| {})
            .unwrap();
        assert_eq!(
            fs::read(l.at("moi/Comptes/Budget été.txt")).unwrap(),
            b"deux mots"
        );
        assert_eq!(find("e\u{301}TÉ.t").len(), 2);
        assert_eq!(find("[1]$").len(), 1);
        assert_eq!(find("*.txt").len(), 4);
        assert_eq!(find("--help").len(), 0);
        assert_eq!(find("b").len(), 0);
        let stop = AtomicBool::new(true);
        assert!(vault.search("budget", &stop).is_err());
    }
}

#[test]
#[ignore = "demande le programme restic"]
fn tries_to_restore_every_month() {
    for format in [Format::Vault, Format::Plain] {
        let l = Lab::new();
        for n in 0..15 {
            l.write(&format!("moi/{n}.bin"), &noise(3000));
        }
        let mut draft = l.draft(&[("moi", true)]);
        draft.format = format;
        let b = l.app.create(draft, PASSWORD, &l.recovery, "").unwrap();
        l.run(&b);
        let trials = || {
            let all = l.history().into_iter();
            all.filter(|e| e.action == Action::Trial)
                .map(|e| (e.state, e.files))
                .collect::<Vec<_>>()
        };
        assert_eq!(trials(), [(State::Success, 10)]);
        assert!(l.app.get(&b.id).unwrap().tried.is_some());
        l.run(&b);
        assert_eq!(trials().len(), 1);

        // Le mois suivant, tous les contenus sont abîmés sans que leur taille change.
        let data = match format {
            Format::Vault => b.vault_path().join("data"),
            Format::Plain => b.folder.join("Fichiers"),
        };
        let mut left = vec![data];
        let mut spoiled = Vec::new();
        while let Some(p) = left.pop() {
            if p.is_dir() {
                left.extend(fs::read_dir(&p).unwrap().map(|e| e.unwrap().path()));
            } else if fs::metadata(&p).unwrap().len() >= 3000 {
                let good = fs::read(&p).unwrap();
                let mut perms = fs::metadata(&p).unwrap().permissions();
                #[allow(clippy::permissions_set_readonly_false)]
                perms.set_readonly(false);
                fs::set_permissions(&p, perms).unwrap();
                fs::write(&p, noise(good.len())).unwrap();
                spoiled.push((p, good));
            }
        }
        let file = l.at("reglages/sauvegardes.json");
        let age = || {
            let mut json: serde_json::Value =
                serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
            json["backups"][0]["tried"] = "2020-01-01T00:00:00Z".into();
            fs::write(&file, json.to_string()).unwrap();
        };
        age();
        l.run(&b);
        assert_eq!(trials()[0], (State::Failed, 0));
        let now = l.app.get(&b.id).unwrap();
        assert!(now.unreadable.is_some());
        let prefs = Preferences::default();
        let warned = alerts(&now, &prefs, None, jiff::Timestamp::now());
        assert_eq!(warned, [Alert::Damaged]);

        // Réparé : l'alerte disparaît au passage suivant, sans attendre un mois.
        for (p, good) in spoiled {
            fs::write(p, good).unwrap();
        }
        l.run(&b);
        assert_eq!(trials()[0].0, State::Success);
        assert!(l.app.get(&b.id).unwrap().unreadable.is_none());
    }
}

#[test]
#[ignore = "demande le programme restic"]
fn keeps_everything_when_most_files_change_at_once() {
    for format in [Format::Vault, Format::Plain] {
        let l = Lab::new();
        let name = |i: usize| format!("moi/projet/{i}.txt");
        let fill = |from: usize, to: usize, word: &str| {
            for i in from..to {
                l.write(&name(i), format!("{word} {i}").as_bytes());
            }
        };
        fill(0, 60, "original");
        let mut draft = l.draft(&[("moi", true)]);
        draft.format = format;
        draft.options.keep = Keep::Last;
        let b = l.app.create(draft, PASSWORD, &l.recovery, "").unwrap();
        fs::create_dir_all(l.at("archives")).unwrap();
        l.app
            .add_copy(&b.id, &l.at("archives"), None, "", When::Month { keep: 1 })
            .unwrap();
        let months = l.at("archives/Projets clients, archives");
        let month = || {
            fs::read_dir(&months)
                .unwrap()
                .map(|e| e.unwrap().file_name().into_string().unwrap())
                .filter(|n| n.starts_with("20"))
                .collect::<Vec<_>>()
        };
        let suspect = || l.app.get(&b.id).unwrap().suspect;
        let count = || l.app.known_vault(&b.id).unwrap().versions().unwrap().len();
        l.run(&b);

        // Travail normal, puis un dossier renommé : rien à signaler.
        fill(0, 20, "modifié");
        l.run(&b);
        fs::rename(l.at("moi/projet"), l.at("moi/ancien")).unwrap();
        l.run(&b);
        fs::rename(l.at("moi/ancien"), l.at("moi/projet")).unwrap();
        l.run(&b);
        assert_eq!((suspect(), count()), (None, 1), "{format:?}");

        // Un rançongiciel chiffre la moitié des fichiers et change leur nom.
        let current = month().remove(0);
        fs::rename(months.join(&current), months.join("2020-01")).unwrap();
        for i in 0..30 {
            fs::remove_file(l.at(&name(i))).unwrap();
            l.write(&format!("{}.chiffre", name(i)), &noise(500 + i));
        }
        let since = l.run(&b).started;
        let found = suspect().unwrap();
        assert_eq!((found.lost, found.of, &found.since), (30, 60, &since));
        fill(30, 31, "encore");
        l.run(&b);
        assert_eq!(suspect().unwrap().since, since, "la première date reste");
        assert_eq!(count(), 3);
        assert_eq!(month().len(), 2);

        // « C'est normal » : le ménage reprend.
        l.app.accept_changes(&b.id).unwrap();
        l.run(&b);
        assert_eq!((suspect(), count()), (None, 1));

        // Moins de fichiers choisis : c'est voulu.
        let mut fewer = b.selection.clone();
        fewer.skip_names.push("*.chiffre".into());
        l.app.update_selection(&b.id, fewer).unwrap();
        l.run(&b);
        assert_eq!(suspect(), None);

        // Un emplacement débranché n'est pas un effacement.
        fill(60, 100, "original");
        l.write("usb/a.txt", b"a");
        let rules = [(l.at("moi"), true), (l.at("usb"), true)].into();
        let both = Selection {
            rules,
            ..b.selection.clone()
        };
        l.app.update_selection(&b.id, both).unwrap();
        l.run(&b);
        fs::rename(l.at("moi"), l.at("parti")).unwrap();
        assert_eq!(l.run(&b).outcome, Outcome::Incomplete);
        assert_eq!(suspect(), None);
        fs::rename(l.at("parti"), l.at("moi")).unwrap();
        l.run(&b);

        // Presque tout est effacé.
        for i in 30..100 {
            fs::remove_file(l.at(&name(i))).unwrap();
        }
        l.run(&b);
        assert_eq!(suspect().unwrap().lost, 70);
        assert!(count() >= 2);
    }
}
