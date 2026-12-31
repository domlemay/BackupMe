//! Une sauvegarde complète sur un serveur, du mot de passe tapé une fois
//! jusqu'à la restauration depuis un autre ordinateur.
//!
//! `BACKUPME_COMPTE=nom:motdepasse@127.0.0.1:port` désigne un compte fait pour
//! l'essai : tout ce qu'il contient peut être effacé.

use backupme_core::{
    backups::{Backup, Backups, Error, Launch, NewBackup, Secrets},
    copies::When,
    restic::{default_binary, Restic},
    selection::Selection,
    server::{fingerprint, Link, Login, Server},
    settings::Options,
    vault::{new_recovery_key, Place},
};
use std::{
    collections::HashMap,
    fs,
    path::Path,
    sync::{atomic::AtomicBool, Arc, Mutex},
};

const PASSWORD: &str = "un mot de passe d'essai";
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

fn app(dir: &Path, keys: Memory) -> Backups {
    let mut restic = Restic::new(default_binary());
    restic.bridge = env!("CARGO_BIN_EXE_backupme-service").into();
    Backups::new(dir.join("reglages"), None, restic, Box::new(keys))
}

fn run(app: &Backups, b: &Backup) {
    app.run(&b.id, Launch::default(), &GO, &mut |_| {}).unwrap();
}

#[test]
#[ignore = "demande restic et un compte sur un serveur"]
fn a_backup_lives_on_a_server() {
    let Ok(account) = std::env::var("BACKUPME_COMPTE") else {
        eprintln!("BACKUPME_COMPTE n'est pas donné : essai non fait");
        return;
    };
    let (login, address) = account.rsplit_once('@').unwrap();
    let (user, word) = login.split_once(':').unwrap();
    let (host, port) = address.rsplit_once(':').unwrap();
    let port = port.parse().unwrap();
    let server = Server {
        host: host.into(),
        port,
        user: user.into(),
        fingerprint: fingerprint(host, port).unwrap(),
    };
    let link = Link::open(&server, &Login::Password(word.into())).unwrap();
    let home = link.resolve("~").unwrap();
    for f in ["BackupMe", "copies", "archives"] {
        link.remove_folder(&format!("{home}/{f}")).unwrap();
    }
    let keys_file = format!("{home}/.ssh/authorized_keys");
    let keys_before = link.read(&keys_file).unwrap_or_default();

    let dir = tempfile::tempdir().unwrap();
    let at = |p: &str| dir.path().join(p);
    fs::create_dir_all(at("moi")).unwrap();
    fs::create_dir_all(at("cle")).unwrap();
    fs::write(at("moi/été.txt"), "première").unwrap();
    let keys = Memory::default();
    let mine = app(dir.path(), keys.clone());
    let recovery = new_recovery_key().unwrap();
    let new = NewBackup {
        name: "Projets clients".into(),
        selection: Selection {
            rules: [(at("moi"), true)].into(),
            skip_temporary: true,
            skip_names: vec![],
        },
        destination: "BackupMe".into(),
        server: Some(server.clone()),
        options: Options::default(),
    };

    assert_eq!(mine.destination(&new, "mauvais"), Err(Error::ServerRefused));
    let place = mine.destination(&new, word).unwrap();
    assert!(!place.in_use && place.free.is_some());
    assert_eq!(
        place.folder,
        Path::new(&format!("{home}/BackupMe/Projets clients"))
    );

    let b = mine.create(new.clone(), PASSWORD, &recovery, word).unwrap();
    assert!(mine.destination(&new, word).unwrap().in_use);
    run(&mine, &b);
    fs::write(at("moi/été.txt"), "seconde").unwrap();

    // Une copie sur le même serveur, une par mois, et une sur une clé.
    let account = Some(server.clone());
    mine.add_copy(
        &b.id,
        Path::new("copies"),
        account.clone(),
        word,
        When::Backup,
    )
    .unwrap();
    let month = When::Month { keep: 2 };
    mine.add_copy(&b.id, Path::new("archives"), account, word, month)
        .unwrap();
    run(&mine, &b);
    let now = mine.get(&b.id).unwrap();
    for c in &now.copies {
        assert!(c.done.is_some() && c.error.is_none(), "{c:?}");
    }
    assert!(now.space().unwrap().free > 0);
    let key = mine
        .quick_copy(&b.id, &at("cle"), true, &GO, &mut |_, _| {})
        .unwrap();

    // Un autre ordinateur, avec le mot de passe du serveur seulement.
    let other = tempfile::tempdir().unwrap();
    let theirs = app(other.path(), Memory::default());
    let from = |p: &str| (server.clone(), p.to_owned());
    let copy = "copies/Projets clients";
    let refused = theirs.open_folder(Path::new(copy), Some(from("mauvais")), PASSWORD);
    assert_eq!(refused.unwrap_err(), Error::ServerRefused);
    for (folder, remote) in [
        (b.folder.as_path(), Some(from(word))),
        (Path::new(copy), Some(from(word))),
        (key.as_path(), None),
    ] {
        let v = theirs.open_folder(folder, remote, &recovery).unwrap();
        let versions = v.versions().unwrap();
        assert_eq!(versions.len(), 2);
        let to = tempfile::tempdir().unwrap();
        let place = Place::Folder(to.path().into());
        v.restore(&versions[1], &[], &place, "essai", &GO, &mut |_| {})
            .unwrap();
        let found = walk(to.path());
        assert_eq!(found, ["première"], "{}", folder.display());
    }

    // Le dossier au-dessus suffit s'il ne contient qu'une sauvegarde.
    theirs
        .open_folder(Path::new("copies"), Some(from(word)), PASSWORD)
        .unwrap();
    link.create_folders(&format!("{home}/copies/Autre/coffre/keys"))
        .unwrap();
    link.write(&format!("{home}/copies/Autre/coffre/config"), b"x")
        .unwrap();
    let r = theirs.open_folder(Path::new("copies"), Some(from(word)), PASSWORD);
    let names = vec!["Autre".to_owned(), "Projets clients".to_owned()];
    assert_eq!(r.unwrap_err(), Error::SeveralVaults { names });

    // Le serveur a oublié cet ordinateur : le mot de passe rétablit l'accès.
    link.write(&keys_file, &keys_before).unwrap();
    let r = mine.run(&b.id, Launch::default(), &GO, &mut |_| {});
    assert_eq!(r.unwrap_err(), Error::ServerRefused);
    mine.reconnect(&b.id, None, server.clone(), word).unwrap();
    run(&mine, &b);

    let changed = Server {
        fingerprint: "SHA256:autre".into(),
        ..server.clone()
    };
    let r = mine.reconnect(&b.id, None, changed, word);
    assert!(matches!(r, Err(Error::ServerChanged { .. })), "{r:?}");

    // Retirée de la liste : la clé part, les données restent.
    mine.forget(&b.id, PASSWORD).unwrap();
    assert_eq!(link.read(&keys_file).unwrap_or_default(), keys_before);
    let vault = format!("{home}/BackupMe/Projets clients/coffre/config");
    assert!(link.exists(&vault).unwrap());
}

/// Contenu de tous les fichiers sous ce dossier.
fn walk(folder: &Path) -> Vec<String> {
    let mut all = Vec::new();
    for e in fs::read_dir(folder).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            all.extend(walk(&p));
        } else {
            all.push(fs::read_to_string(p).unwrap());
        }
    }
    all
}
