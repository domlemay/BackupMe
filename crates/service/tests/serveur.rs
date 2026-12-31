//! Connexion à un vrai serveur OpenSSH, lancé pour l'essai dans un dossier
//! temporaire. Rien du compte qui fait l'essai n'est touché.
#![cfg(target_os = "linux")]

use backupme_core::{
    restic::default_binary,
    server::{authorized_line, fingerprint, read_failure, route, Error, Link, Login, Server},
    server::{BRIDGE_ARG, BRIDGE_ENV},
};
use std::{
    fs,
    net::{TcpListener, TcpStream},
    path::Path,
    process::{Child, Command, Output, Stdio},
    time::Duration,
};

const FIRST: &str = "premiere cle";

struct Sshd {
    dir: tempfile::TempDir,
    child: Child,
    server: Server,
}

impl Drop for Sshd {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn start() -> Sshd {
    let dir = tempfile::tempdir().unwrap();
    let at = |p: &str| dir.path().join(p).display().to_string();
    fs::create_dir_all(at("maison/.ssh")).unwrap();
    let line = authorized_line(FIRST).unwrap();
    // Sans retour de ligne à la fin, comme beaucoup de fichiers écrits à la main.
    fs::write(at("maison/.ssh/authorized_keys"), line).unwrap();
    let made = Command::new("ssh-keygen")
        .args(["-q", "-t", "ed25519", "-N", "", "-f", &at("cle")])
        .status()
        .unwrap();
    assert!(made.success());
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let config = format!(
        "ListenAddress 127.0.0.1:{port}\nHostKey {}\nPidFile none\nStrictModes no\n\
         AuthorizedKeysFile {}\nUsePAM no\nPasswordAuthentication no\n\
         Subsystem sftp internal-sftp -d {}\n",
        at("cle"),
        at("maison/.ssh/authorized_keys"),
        at("maison"),
    );
    fs::write(at("config"), config).unwrap();
    let _ = fs::create_dir_all("/run/sshd");
    let child = Command::new("/usr/sbin/sshd")
        .args(["-D", "-e", "-f", &at("config")])
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    for _ in 0..100 {
        if TcpStream::connect(("127.0.0.1", port)).is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let user = Command::new("id").arg("-un").output().unwrap().stdout;
    Sshd {
        dir,
        child,
        server: Server {
            host: "127.0.0.1".into(),
            port,
            user: String::from_utf8(user).unwrap().trim().into(),
            fingerprint: fingerprint("127.0.0.1", port).unwrap(),
        },
    }
}

fn restic(s: &Server, login: &Login, folder: &str, args: &[&str]) -> Output {
    let me = env!("CARGO_BIN_EXE_backupme-service");
    let cache = tempfile::tempdir().unwrap();
    Command::new(default_binary())
        .env("RESTIC_PASSWORD", "essai seulement")
        .env(BRIDGE_ENV, route(s, login).unwrap())
        .args(["-o", &format!("sftp.command='{me}' {BRIDGE_ARG}")])
        .args(["--repo", &format!("sftp:serveur:{folder}"), "--cache-dir"])
        .arg(cache.path())
        .args(args)
        .output()
        .unwrap()
}

#[test]
#[ignore = "demande restic et OpenSSH"]
fn a_server_is_checked_authorized_and_used_by_restic() {
    let sshd = start();
    let s = &sshd.server;
    let first = Login::Computer(FIRST.into());
    let second = Login::Computer("seconde cle".into());

    // La clé du serveur est celle que ssh-keygen annonce.
    let said = Command::new("ssh-keygen")
        .args(["-l", "-f"])
        .arg(sshd.dir.path().join("cle.pub"))
        .output()
        .unwrap();
    let said = String::from_utf8(said.stdout).unwrap();
    assert!(said.contains(&s.fingerprint), "{said}");

    assert!(matches!(Link::open(s, &second), Err(Error::Refused)));
    let link = Link::open(s, &first).unwrap();
    link.authorize("seconde cle").unwrap();
    link.authorize("seconde cle").unwrap();
    let keys = fs::read_to_string(sshd.dir.path().join("maison/.ssh/authorized_keys")).unwrap();
    let expected = [FIRST, "seconde cle"].map(|k| authorized_line(k).unwrap() + "\n");
    assert_eq!(keys, expected.concat(), "les autres clés restent");

    let link = Link::open(s, &second).unwrap();
    let home = link.resolve("~").unwrap();
    assert_eq!(Path::new(&home), sshd.dir.path().join("maison"));
    let vault = format!("{home}/Sauvegardes été/coffre");
    link.create_folders(&vault).unwrap();
    link.create_folders(&vault).unwrap();
    assert!(link.room(&vault).unwrap().total > 0);
    let big: Vec<u8> = (0..3_000_000u32).map(|n| (n * 7 % 251) as u8).collect();
    link.write(&format!("{home}/gros"), &big).unwrap();
    assert_eq!(link.read(&format!("{home}/gros")).unwrap(), big);
    assert!(!link.exists(&format!("{home}/absent")).unwrap());

    let ok = |args: &[&str]| {
        let o = restic(s, &second, &vault, args);
        let said = String::from_utf8_lossy(&o.stderr).into_owned();
        assert!(o.status.success(), "{args:?} : {said}");
    };
    ok(&["init"]);
    ok(&["backup", &format!("{home}/gros")]);
    ok(&["check", "--read-data"]);
    let back = sshd.dir.path().join("retour");
    ok(&["restore", "latest", "--target", back.to_str().unwrap()]);
    let found = back.join(home.trim_start_matches('/')).join("gros");
    assert_eq!(fs::read(found).unwrap(), big);
    assert_eq!(
        link.list(&vault)
            .unwrap()
            .iter()
            .filter(|i| i.folder)
            .count(),
        5
    );

    // Un autre serveur à la même adresse, ou une clé retirée : rien ne part.
    let other = Server {
        fingerprint: "SHA256:autre".into(),
        ..s.clone()
    };
    let failure = |s: &Server, l: &Login| {
        let o = restic(s, l, &vault, &["snapshots"]);
        assert!(!o.status.success());
        let said = String::from_utf8_lossy(&o.stderr).into_owned();
        read_failure(&said).unwrap_or_else(|| panic!("{said}"))
    };
    let found = s.fingerprint.clone();
    assert_eq!(failure(&other, &second), Error::Changed { found });
    let gone = Login::Computer("jamais autorisee".into());
    assert_eq!(failure(s, &gone), Error::Refused);
}
