//! Copies lisibles : elles s'ouvrent sans BackupMe, et sans restic.

use super::*;
use backupme_core::vault::Vault;

impl Lab {
    fn plain(&self, rules: &[(&str, bool)]) -> Backup {
        let draft = NewBackup {
            format: Format::Plain,
            ..self.draft(rules)
        };
        self.app.create(draft, "", "", "").unwrap()
    }

    /// Contenu d'un dossier de la copie, sans tenir compte de l'endroit d'où
    /// viennent les fichiers : seulement le nom et le contenu.
    fn shown(&self, folder: &Path) -> BTreeMap<String, String> {
        let all = if folder.is_dir() {
            tree(folder)
        } else {
            BTreeMap::new()
        };
        all.into_iter()
            .filter_map(|(p, c)| {
                let name = p.file_name()?.to_str()?.to_owned();
                Some((name, String::from_utf8_lossy(&c?).into_owned()))
            })
            .collect()
    }
}

fn pairs(all: &[(&str, &str)]) -> BTreeMap<String, String> {
    all.iter()
        .map(|(a, b)| ((*a).into(), (*b).into()))
        .collect()
}

fn back(v: &Vault, version: usize, to: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
    let all = v.versions().unwrap();
    let place = Place::Folder(to.into());
    let done = v
        .restore(&all[version], &[], &place, "restauré", &GO, &mut |_| {})
        .unwrap();
    assert_eq!(done.problems.count, 0, "{done:?}");
    let found = tree(to);
    fs::remove_dir_all(to).unwrap();
    found
}

#[test]
fn a_changed_then_deleted_file_is_found_at_the_right_date() {
    let l = Lab::new();
    l.write("moi/Projets/plan.txt", b"un");
    l.write("moi/Projets/stable.txt", b"pareil");
    l.write("moi/Projets/note.tmp", b"non");
    fs::create_dir_all(l.at("moi/Projets/vide")).unwrap();
    let b = l.plain(&[("moi/Projets", true)]);
    let mut states = Vec::new();
    let first = l.run(&b);
    assert_eq!((first.outcome, first.files), (Outcome::Success, 2));
    states.push(tree(&l.at("moi/Projets")));

    l.write("moi/Projets/plan.txt", b"deux, plus long");
    l.run(&b);
    states.push(tree(&l.at("moi/Projets")));
    fs::remove_file(l.at("moi/Projets/plan.txt")).unwrap();
    fs::remove_dir(l.at("moi/Projets/vide")).unwrap();
    let third = l.run(&b);
    assert_eq!(third.added, 0, "rien de neuf à copier");
    states.push(tree(&l.at("moi/Projets")));

    // Sans BackupMe : la date du dossier dit quand le fichier était là.
    let vault = l.app.known_vault(&b.id).unwrap();
    let versions = vault.versions().unwrap();
    let old = b.folder.join("Anciennes versions");
    let dated = |n: usize| l.shown(&old.join(&versions[n].id));
    assert_eq!(
        l.shown(&b.folder.join("Fichiers")),
        pairs(&[("stable.txt", "pareil")])
    );
    assert_eq!(dated(2), pairs(&[("plan.txt", "un")]));
    assert_eq!(dated(1), pairs(&[("plan.txt", "deux, plus long")]));
    assert!(b.folder.join("LISEZ-MOI.txt").is_file());
    assert!(!b.folder.join("coffre").exists());

    // Avec BackupMe, ici comme sur un autre ordinateur, sans mot de passe.
    let other = app(&l.at("autre"), Memory::default());
    let theirs = other.open_folder(&b.folder, None, "").unwrap();
    for v in [&vault, &theirs] {
        for (n, state) in states.iter().rev().enumerate() {
            let mut expected = state.clone();
            expected.remove(Path::new("note.tmp"));
            let found = back(v, n, &l.at("recupere"));
            let found: BTreeMap<_, _> = found
                .into_iter()
                .filter_map(|(p, c)| Some((p.strip_prefix("Projets").ok()?.to_owned(), c)))
                .filter(|(p, _)| !p.as_os_str().is_empty())
                .collect();
            assert_eq!(found, expected, "version {n}");
        }
    }
    let root = vault.browse(&versions[2], "").unwrap();
    let inside = vault.browse(&versions[2], &root[0].path).unwrap();
    let state = |n: &str| inside.iter().find(|i| i.name == n).unwrap().state;
    assert_eq!(state("plan.txt"), ItemState::Missing);
    assert_eq!(state("stable.txt"), ItemState::Same);
    vault.check().unwrap();
}

#[test]
fn removing_versions_keeps_every_other_one_whole() {
    // Chaque version est effacée à son tour, sur la même histoire.
    for gone in 0..4 {
        let l = Lab::new();
        let b = l.plain(&[("moi", true)]);
        let mut states = Vec::new();
        for (n, a) in ["un", "un", "trois", "trois"].iter().enumerate() {
            l.write("moi/a.txt", a.as_bytes());
            l.write("moi/fixe.txt", b"fixe");
            l.write(&format!("moi/sous/{n}.txt"), n.to_string().as_bytes());
            if n > 0 {
                fs::remove_file(l.at(&format!("moi/sous/{}.txt", n - 1))).unwrap();
            }
            // Une même taille et une même date cacheraient un changement.
            let f = fs::File::options()
                .write(true)
                .open(l.at("moi/a.txt"))
                .unwrap();
            let at =
                std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000 + a.len() as u64);
            f.set_modified(at).unwrap();
            l.run(&b);
            states.push(tree(&l.at("moi")));
        }
        let vault = l.app.known_vault(&b.id).unwrap();
        let id = vault.versions().unwrap()[3 - gone].id.clone();
        vault.forget_one(&id, &GO).unwrap();
        states.remove(gone);
        vault.check().unwrap();
        assert_eq!(vault.versions().unwrap().len(), 3);
        for (n, state) in states.iter().rev().enumerate() {
            let found = back(&vault, n, &l.at("recupere"));
            let found: BTreeMap<_, _> = found
                .into_iter()
                .filter_map(|(p, c)| Some((p.strip_prefix("moi").ok()?.to_owned(), c)))
                .filter(|(p, _)| !p.as_os_str().is_empty())
                .collect();
            assert_eq!(&found, state, "sans {gone}, version {n}");
        }
        assert!(!b.folder.join("Anciennes versions").join(&id).exists());
        // La suite repart d'un état sain.
        assert_eq!(l.run(&b).outcome, Outcome::Success);
        vault.check().unwrap();
    }
}

#[test]
fn keeps_only_the_last_version_when_asked() {
    let l = Lab::new();
    l.write("moi/a.txt", b"un");
    let b = l.plain(&[("moi", true)]);
    let options = Options {
        keep: Keep::Last,
        ..Options::default()
    };
    l.app.update_options(&b.id, options).unwrap();
    l.run(&b);
    l.write("moi/a.txt", b"deux!");
    l.run(&b);
    let vault = l.app.known_vault(&b.id).unwrap();
    assert_eq!(vault.versions().unwrap().len(), 1);
    assert_eq!(l.shown(&b.folder.join("Anciennes versions")), pairs(&[]));
    assert_eq!(
        l.shown(&b.folder.join("Fichiers")),
        pairs(&[("a.txt", "deux!")])
    );
}

#[test]
fn a_stopped_backup_resumes_and_loses_no_version() {
    let l = Lab::new();
    l.write("moi/a.txt", b"avant");
    l.write("moi/parti.txt", b"parti");
    let b = l.plain(&[("moi", true)]);
    l.run(&b);
    let before = tree(&l.at("moi"));
    fs::remove_file(l.at("moi/parti.txt")).unwrap();
    l.write("moi/a.txt", b"apres");
    for i in 0..40 {
        l.write(&format!("moi/gros{i}.bin"), &noise(4_000_000));
    }
    let cancel = AtomicBool::new(false);
    let r = l.app.run(&b.id, Launch::default(), &cancel, &mut |p| {
        if p.files_done > 4 {
            cancel.store(true, Ordering::Relaxed);
        }
    });
    assert_eq!(r.unwrap_err(), Error::Cancelled);
    let vault = l.app.known_vault(&b.id).unwrap();
    let strip = |all: BTreeMap<PathBuf, Option<Vec<u8>>>| -> BTreeMap<_, _> {
        all.into_iter()
            .filter_map(|(p, c)| Some((p.strip_prefix("moi").ok()?.to_owned(), c)))
            .filter(|(p, _)| !p.as_os_str().is_empty())
            .collect()
    };
    assert_eq!(vault.versions().unwrap().len(), 1);
    assert!(strip(back(&vault, 0, &l.at("recupere"))) == before);

    let run = l.run(&b);
    assert_eq!((run.outcome, run.files), (Outcome::Success, 41));
    assert!(run.added < 160_000_000, "ce qui était copié l'est resté");
    vault.check().unwrap();
    assert!(strip(back(&vault, 0, &l.at("recupere"))) == tree(&l.at("moi")));
    assert!(strip(back(&vault, 1, &l.at("recupere"))) == before);
    let partial = tree(&b.folder)
        .into_keys()
        .filter(|p| p.to_string_lossy().contains(".backupme-partiel"))
        .count();
    assert_eq!(partial, 0);
}

#[test]
fn damage_is_repaired_from_the_original_or_reported() {
    let l = Lab::new();
    l.write("moi/a.txt", b"original");
    l.write("moi/b.txt", b"premier");
    let b = l.plain(&[("moi", true)]);
    l.run(&b);
    l.write("moi/b.txt", b"second!!");
    l.run(&b);
    let vault = l.app.known_vault(&b.id).unwrap();
    let find = |folder: &str, name: &str| {
        let at = b.folder.join(folder);
        let p = tree(&at).into_keys().find(|p| p.ends_with(name)).unwrap();
        at.join(p)
    };
    let a = find("Fichiers", "a.txt");
    fs::write(&a, b"abime !!").unwrap();
    assert!(vault.check().is_err());
    vault.check_part(1, 1, &GO).unwrap();
    assert_eq!(fs::read(&a).unwrap(), b"original");

    // L'ancienne version n'a plus d'original : le contrôle le dit.
    fs::write(find("Anciennes versions", "b.txt"), b"PREMIER").unwrap();
    assert!(vault.check_part(1, 1, &GO).is_err());
    let v = &vault.versions().unwrap()[1];
    let place = Place::Folder(l.at("recupere"));
    let done = vault
        .restore(v, &[], &place, "restauré", &GO, &mut |_| {})
        .unwrap();
    assert_eq!(done.problems.count, 1);
    assert!(
        !l.at("recupere/moi/b.txt").exists(),
        "rien d'abîmé n'est rendu"
    );

    // Un fichier effacé de la copie revient à la sauvegarde suivante.
    fs::remove_file(&a).unwrap();
    l.run(&b);
    assert_eq!(fs::read(&a).unwrap(), b"original");
}

#[test]
fn readable_copies_follow_the_main_one() {
    let l = Lab::new();
    l.write("moi/a.txt", b"un");
    l.write("moi/fixe.txt", b"fixe");
    let b = l.plain(&[("moi", true)]);
    for d in ["autre", "archives", "usb"] {
        fs::create_dir_all(l.at(d)).unwrap();
    }
    let add = |to: &str, when| l.app.add_copy(&b.id, &l.at(to), None, "", when);
    add("autre", When::Backup).unwrap();
    add("archives", When::Month { keep: 2 }).unwrap();
    assert_eq!(add("autre", When::Backup), Err(Error::DestinationInUse));
    l.run(&b);
    l.write("moi/a.txt", b"deux!");
    l.run(&b);
    let quick = || {
        l.app
            .quick_copy(&b.id, &l.at("usb"), true, &GO, &mut |_, _| {})
    };
    quick().unwrap();
    l.write("moi/a.txt", b"trois!!");
    l.run(&b);
    quick().unwrap();
    let now = l.app.get(&b.id).unwrap();
    assert!(
        now.copies
            .iter()
            .all(|c| c.done.is_some() && c.error.is_none()),
        "{now:?}"
    );
    let main = tree(&b.folder);
    for to in ["autre", "usb"] {
        let copy = l.at(to).join("Projets clients");
        assert!(tree(&copy) == main, "{to}");
        let v = l.app.open_folder(&copy, None, "").unwrap();
        v.check().unwrap();
        assert_eq!(v.versions().unwrap().len(), 3);
    }

    // Une version effacée part aussi des copies à la prochaine sauvegarde.
    let vault = l.app.known_vault(&b.id).unwrap();
    let id = vault.versions().unwrap()[2].id.clone();
    vault.forget_one(&id, &GO).unwrap();
    l.run(&b);
    let names = |p: &Path| tree(p).into_keys().collect::<Vec<_>>();
    assert_eq!(names(&l.at("autre/Projets clients")), names(&b.folder));
    assert!(tree(&l.at("autre/Projets clients")) == tree(&b.folder));
}

#[test]
#[cfg(unix)]
fn links_unreadable_files_and_odd_names_are_handled() {
    use std::os::unix::fs::{symlink, PermissionsExt};
    let l = Lab::new();
    l.write("moi/vrai.txt", b"vrai");
    l.write("moi/script.sh", b"#!/bin/sh");
    fs::set_permissions(l.at("moi/script.sh"), fs::Permissions::from_mode(0o750)).unwrap();
    symlink("vrai.txt", l.at("moi/lien")).unwrap();
    symlink("..", l.at("moi/boucle")).unwrap();
    let b = l.plain(&[("moi", true)]);
    l.run(&b);
    let vault = l.app.known_vault(&b.id).unwrap();
    let v = &vault.versions().unwrap()[0];
    let place = Place::Folder(l.at("recupere"));
    vault
        .restore(v, &[], &place, "restauré", &GO, &mut |_| {})
        .unwrap();
    let to = l.at("recupere/moi");
    assert_eq!(
        fs::read_link(to.join("lien")).unwrap(),
        Path::new("vrai.txt")
    );
    let mode = fs::metadata(to.join("script.sh"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o750);

    fs::remove_file(l.at("moi/boucle")).unwrap();
    // Un fichier remplacé par un dossier du même nom, puis l'inverse.
    fs::remove_file(l.at("moi/vrai.txt")).unwrap();
    l.write("moi/vrai.txt/dedans.txt", b"dedans");
    assert_eq!(l.run(&b).outcome, Outcome::Success);
    fs::remove_dir_all(l.at("moi/vrai.txt")).unwrap();
    l.write("moi/vrai.txt", b"encore");
    assert_eq!(l.run(&b).outcome, Outcome::Success);
    vault.check().unwrap();
    let found = back(&vault, 1, &l.at("recupere2"));
    assert_eq!(
        found[Path::new("moi/vrai.txt/dedans.txt")],
        Some(b"dedans".to_vec())
    );
}

#[test]
fn a_foreign_list_cannot_write_outside_the_chosen_folder() {
    let l = Lab::new();
    l.write("moi/a.txt", b"un");
    let b = l.plain(&[("moi", true)]);
    l.run(&b);
    let index = b.folder.join("backupme/versions.json");
    let good = fs::read_to_string(&index).unwrap();
    let id = l.app.known_vault(&b.id).unwrap().versions().unwrap()[0]
        .id
        .clone();
    fs::write(&index, good.replace(&id, "../../moi")).unwrap();
    let vault = l.app.open_folder(&b.folder, None, "").unwrap();
    assert!(vault.versions().is_err());
}
