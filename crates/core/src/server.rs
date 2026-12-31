//! Serveur ou VPS joint par SFTP.
//!
//! restic parle au serveur à travers `bridge`, une connexion SSH faite par ce
//! programme : rien à installer, et la clé ne passe jamais par un fichier ni
//! par un argument. Elle découle de la clé de l'ordinateur gardée par le
//! trousseau, donc aucun autre secret n'est à ranger.

use russh::{
    client::{self, AuthResult, Handle, KeyboardInteractiveAuthResponse},
    keys::{
        ssh_key::private::Ed25519Keypair, HashAlg, PrivateKey, PrivateKeyWithHashAlg,
        PublicKeyOrCertificate,
    },
    Disconnect,
};
use russh_sftp::{
    client::{error::Error as SftpError, SftpSession},
    protocol::{FileAttributes, OpenFlags, StatusCode},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fmt, io,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{io::AsyncWriteExt, runtime::Runtime, time::timeout};

const CONNECT: Duration = Duration::from_secs(20);
/// Variable d'environnement lue par `bridge`.
pub const BRIDGE_ENV: &str = "BACKUPME_SERVEUR";
/// Argument qui transforme ce programme en pont pour restic.
pub const BRIDGE_ARG: &str = "pont-sftp";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Server {
    pub host: String,
    pub port: u16,
    pub user: String,
    /// Empreinte de la clé du serveur, acceptée par la personne.
    pub fingerprint: String,
}

/// Façon de prouver qui on est. Ne s'affiche jamais.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Login {
    /// Tapé une fois, pour installer la clé.
    Password(String),
    /// Clé de l'ordinateur, dont découle la clé SSH.
    Computer(String),
}

impl fmt::Debug for Login {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("Login(caché)")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Adresse introuvable, port fermé ou connexion coupée.
    Unreachable(String),
    /// Le serveur n'est plus celui que la personne a accepté.
    Changed {
        found: String,
    },
    /// Nom, mot de passe ou clé refusés.
    Refused,
    Missing,
    Denied,
    Full,
    Other(String),
}

impl From<russh::Error> for Error {
    fn from(e: russh::Error) -> Self {
        Error::Unreachable(e.to_string())
    }
}

impl From<SftpError> for Error {
    fn from(e: SftpError) -> Self {
        match e {
            SftpError::Status(s) => match s.status_code {
                StatusCode::NoSuchFile => Error::Missing,
                StatusCode::PermissionDenied => Error::Denied,
                _ => Error::Other(s.error_message),
            },
            SftpError::IO(d) => Error::Unreachable(d),
            SftpError::Timeout => Error::Unreachable("délai dépassé".into()),
            e => Error::Other(e.to_string()),
        }
    }
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        match e.kind() {
            io::ErrorKind::NotFound => Error::Missing,
            io::ErrorKind::PermissionDenied => Error::Denied,
            io::ErrorKind::StorageFull => Error::Full,
            _ => Error::Unreachable(e.to_string()),
        }
    }
}

/// Vérifie l'empreinte du serveur, ou la note s'il n'y en a pas à comparer.
struct Check {
    expected: Option<String>,
    found: Arc<Mutex<String>>,
}

impl client::Handler for Check {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        key: &PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        let PublicKeyOrCertificate::PublicKey { key, .. } = key else {
            return Ok(false);
        };
        let found = key.fingerprint(HashAlg::Sha256).to_string();
        let ok = self.expected.as_ref().is_none_or(|e| *e == found);
        *self.found.lock().unwrap_or_else(|p| p.into_inner()) = found;
        Ok(ok)
    }
}

async fn reach(
    host: &str,
    port: u16,
    expected: Option<String>,
) -> Result<(Handle<Check>, String), Error> {
    let found = Arc::new(Mutex::new(String::new()));
    let mut config = client::Config::default();
    config.keepalive_interval = Some(Duration::from_secs(30));
    config.nodelay = true;
    let check = Check {
        expected: expected.clone(),
        found: Arc::clone(&found),
    };
    let result = timeout(
        CONNECT,
        client::connect(Arc::new(config), (host.trim(), port), check),
    )
    .await
    .map_err(|_| Error::Unreachable("délai dépassé".into()))?;
    let found = found.lock().unwrap_or_else(|p| p.into_inner()).clone();
    match result {
        Ok(h) => Ok((h, found)),
        Err(_) if !found.is_empty() && expected.is_some_and(|e| e != found) => {
            Err(Error::Changed { found })
        }
        Err(e) => Err(e.into()),
    }
}

/// Clé SSH de cet ordinateur pour ce coffre.
fn ssh_key(computer_key: &str) -> PrivateKey {
    let mut h = Sha256::new();
    h.update(b"BackupMe SFTP 1\0");
    h.update(computer_key.as_bytes());
    let mut key = PrivateKey::from(Ed25519Keypair::from_seed(&h.finalize().into()));
    key.set_comment("BackupMe");
    key
}

/// Ligne à ajouter au fichier `authorized_keys` du serveur. `restrict` interdit
/// le terminal et les redirections de réseau.
pub fn authorized_line(computer_key: &str) -> Result<String, Error> {
    ssh_key(computer_key)
        .public_key()
        .to_openssh()
        .map(|k| format!("restrict {k}"))
        .map_err(|e| Error::Other(e.to_string()))
}

async fn sign_in(h: &mut Handle<Check>, user: &str, login: &Login) -> Result<(), Error> {
    let ok = match login {
        Login::Computer(k) => {
            let key = PrivateKeyWithHashAlg::new(Arc::new(ssh_key(k)), None);
            h.authenticate_publickey(user, key).await?.success()
        }
        Login::Password(p) => match h.authenticate_password(user, p.as_str()).await? {
            AuthResult::Success => true,
            // Beaucoup de NAS posent la question autrement.
            AuthResult::Failure { .. } => answer(h, user, p).await?,
        },
    };
    ok.then_some(()).ok_or(Error::Refused)
}

async fn answer(h: &mut Handle<Check>, user: &str, password: &str) -> Result<bool, Error> {
    let mut reply = h
        .authenticate_keyboard_interactive_start(user, None::<String>)
        .await?;
    let mut given = false;
    loop {
        reply = match reply {
            KeyboardInteractiveAuthResponse::Success => return Ok(true),
            KeyboardInteractiveAuthResponse::Failure { .. } => return Ok(false),
            KeyboardInteractiveAuthResponse::InfoRequest { prompts, .. } => {
                // Une seule question cachée : le mot de passe. Un code à usage
                // unique ne peut pas être deviné.
                if prompts.len() > 1 || (given && !prompts.is_empty()) {
                    return Ok(false);
                }
                given |= !prompts.is_empty();
                let answers = prompts.iter().map(|_| password.to_owned()).collect();
                h.authenticate_keyboard_interactive_respond(answers).await?
            }
        };
    }
}

async fn connect(server: &Server, login: &Login) -> Result<Handle<Check>, Error> {
    let expected = Some(server.fingerprint.clone());
    let (mut h, _) = reach(&server.host, server.port, expected).await?;
    timeout(CONNECT, sign_in(&mut h, &server.user, login))
        .await
        .map_err(|_| Error::Unreachable("délai dépassé".into()))??;
    Ok(h)
}

fn runtime() -> Result<Runtime, Error> {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .map_err(Error::from)
}

/// Empreinte du serveur à cette adresse, à faire accepter par la personne.
pub fn fingerprint(host: &str, port: u16) -> Result<String, Error> {
    let rt = runtime()?;
    rt.block_on(async {
        let (h, found) = reach(host, port, None).await?;
        let _ = h.disconnect(Disconnect::ByApplication, "", "fr").await;
        Ok(found)
    })
}

/// Connexion ouverte, utilisée sans `async`.
pub struct Link {
    rt: Runtime,
    // Garde la connexion ouverte.
    _handle: Handle<Check>,
    sftp: SftpSession,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Room {
    pub free: u64,
    pub total: u64,
}

pub struct Item {
    pub name: String,
    pub folder: bool,
    pub size: u64,
}

impl Link {
    pub fn open(server: &Server, login: &Login) -> Result<Self, Error> {
        let rt = runtime()?;
        let (handle, sftp) = rt.block_on(async {
            let h = connect(server, login).await?;
            let c = h.channel_open_session().await?;
            c.request_subsystem(true, "sftp").await?;
            let s = timeout(CONNECT, SftpSession::new(c.into_stream()))
                .await
                .map_err(|_| Error::Unreachable("délai dépassé".into()))??;
            s.set_timeout(60);
            Ok::<_, Error>((h, s))
        })?;
        Ok(Self {
            rt,
            _handle: handle,
            sftp,
        })
    }

    /// Chemin complet, `~` et `.` compris.
    pub fn resolve(&self, path: &str) -> Result<String, Error> {
        let path = match path.trim() {
            "" | "~" => ".",
            p => p.strip_prefix("~/").unwrap_or(p),
        };
        Ok(self.rt.block_on(self.sftp.canonicalize(path))?.to_string())
    }

    pub fn list(&self, folder: &str) -> Result<Vec<Item>, Error> {
        let all = self.rt.block_on(self.sftp.read_dir(folder))?;
        Ok(all
            .map(|e| Item {
                name: e.file_name().to_string(),
                folder: e.metadata().is_dir(),
                size: e.metadata().size.unwrap_or(0),
            })
            .collect())
    }

    pub fn exists(&self, path: &str) -> Result<bool, Error> {
        match self.rt.block_on(self.sftp.metadata(path)) {
            Ok(_) => Ok(true),
            Err(e) => match Error::from(e) {
                Error::Missing => Ok(false),
                e => Err(e),
            },
        }
    }

    /// Crée ce dossier et ceux qui le contiennent.
    pub fn create_folders(&self, path: &str) -> Result<(), Error> {
        let mut at = String::new();
        for part in path.split('/').filter(|p| !p.is_empty()) {
            if !at.is_empty() || path.starts_with('/') {
                at.push('/');
            }
            at.push_str(part);
            if !self.exists(&at)? {
                self.rt.block_on(self.sftp.create_dir(at.as_str()))?;
            }
        }
        Ok(())
    }

    pub fn read(&self, path: &str) -> Result<Vec<u8>, Error> {
        Ok(self.rt.block_on(self.sftp.read(path))?)
    }

    pub fn write(&self, path: &str, content: &[u8]) -> Result<(), Error> {
        self.rt.block_on(async {
            let flags = OpenFlags::CREATE | OpenFlags::TRUNCATE | OpenFlags::WRITE;
            let mut f = self.sftp.open_with_flags(path, flags).await?;
            f.write_all(content).await?;
            f.flush().await?;
            f.close().await?;
            Ok(())
        })
    }

    /// Place du serveur. `None` s'il ne sait pas le dire.
    pub fn room(&self, folder: &str) -> Option<Room> {
        let s = self.rt.block_on(self.sftp.fs_info(folder)).ok()??;
        Some(Room {
            free: s.blocks_avail.checked_mul(s.fragment_size)?,
            total: s.blocks.checked_mul(s.fragment_size)?,
        })
    }

    fn protect(&self, path: &str, mode: u32) -> Result<(), Error> {
        let mut a = FileAttributes::empty();
        a.permissions = Some(mode);
        Ok(self.rt.block_on(self.sftp.set_metadata(path, a))?)
    }

    /// Autorise la clé de cet ordinateur. Les lignes déjà là ne changent pas.
    pub fn authorize(&self, computer_key: &str) -> Result<(), Error> {
        let line = authorized_line(computer_key)?;
        let folder = self.resolve(".")?;
        let folder = format!("{}/.ssh", folder.trim_end_matches('/'));
        if !self.exists(&folder)? {
            self.create_folders(&folder)?;
            self.protect(&folder, 0o700)?;
        }
        let path = format!("{folder}/authorized_keys");
        let old = match self.read(&path) {
            Ok(v) => Some(v),
            Err(Error::Missing) => None,
            // Écrire sans avoir lu couperait l'accès des autres clés.
            Err(e) => return Err(e),
        };
        let mut all = old.clone().unwrap_or_default();
        if all.split(|b| *b == b'\n').any(|l| l == line.as_bytes()) {
            return Ok(());
        }
        if !all.is_empty() && !all.ends_with(b"\n") {
            all.push(b'\n');
        }
        all.extend_from_slice(line.as_bytes());
        all.push(b'\n');
        // D'abord à côté : une coupure ne doit pas laisser un fichier tronqué.
        let part = format!("{path}.backupme");
        self.write(&part, &all)?;
        self.protect(&part, 0o600)?;
        let replaced = self
            .rt
            .block_on(self.sftp.posix_rename(part.as_str(), path.as_str()))?;
        if !replaced {
            self.write(&path, &all)?;
            self.protect(&path, 0o600)?;
            self.rt.block_on(self.sftp.remove_file(part.as_str()))?;
        }
        Ok(())
    }
}

/// Ce que `bridge` doit savoir, par l'environnement.
#[derive(Serialize, Deserialize)]
struct Route {
    server: Server,
    login: Login,
}

pub fn route(server: &Server, login: &Login) -> Result<String, Error> {
    serde_json::to_string(&Route {
        server: server.clone(),
        login: login.clone(),
    })
    .map_err(|e| Error::Other(e.to_string()))
}

/// Relie l'entrée et la sortie de ce programme au serveur. Lancé par restic,
/// à la place de la commande `ssh`. Rend le code de sortie.
pub fn bridge() -> i32 {
    let work = || -> Result<(), Error> {
        let route = std::env::var(BRIDGE_ENV).map_err(|e| Error::Other(e.to_string()))?;
        let route: Route = serde_json::from_str(&route).map_err(|e| Error::Other(e.to_string()))?;
        let rt = runtime()?;
        let result = rt.block_on(async {
            let h = connect(&route.server, &route.login).await?;
            let c = h.channel_open_session().await?;
            c.request_subsystem(true, "sftp").await?;
            let (mut from, mut to) = tokio::io::split(c.into_stream());
            let up = async {
                let r = tokio::io::copy(&mut tokio::io::stdin(), &mut to).await;
                let _ = to.shutdown().await;
                r
            };
            let mut out = tokio::io::stdout();
            let down = tokio::io::copy(&mut from, &mut out);
            tokio::pin!(up, down);
            tokio::select! {
                r = &mut down => { r?; }
                r = &mut up => {
                    r?;
                    // restic a fini : le serveur a un instant pour répondre.
                    let _ = timeout(Duration::from_secs(5), &mut down).await;
                }
            }
            Ok(())
        });
        // Une lecture de l'entrée peut rester en attente.
        rt.shutdown_background();
        result
    };
    match work() {
        Ok(()) => 0,
        Err(e) => {
            // Lu par `read_failure` dans les messages de restic.
            eprintln!("{FAILED}{}", code(&e));
            1
        }
    }
}

const FAILED: &str = "backupme-serveur:";

fn code(e: &Error) -> String {
    match e {
        Error::Unreachable(d) => format!("injoignable:{}", d.replace('\n', " ")),
        Error::Changed { found } => format!("change:{found}"),
        Error::Refused => "refuse:".into(),
        Error::Missing => "absent:".into(),
        Error::Denied => "interdit:".into(),
        Error::Full => "plein:".into(),
        Error::Other(d) => format!("autre:{}", d.replace('\n', " ")),
    }
}

/// Raison donnée par `bridge` dans ce que restic a écrit.
pub fn read_failure(messages: &str) -> Option<Error> {
    let line = messages.lines().find_map(|l| l.split_once(FAILED))?.1;
    let (kind, detail) = line.split_once(':')?;
    let detail = detail.trim().trim_end_matches(['"', '}']).to_owned();
    Some(match kind {
        "injoignable" => Error::Unreachable(detail),
        "change" => Error::Changed { found: detail },
        "refuse" => Error::Refused,
        "absent" => Error::Missing,
        "interdit" => Error::Denied,
        "plein" => Error::Full,
        _ => Error::Other(detail),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ssh_key_follows_the_computer_key() {
        let a = authorized_line("une clé").unwrap();
        assert!(a.starts_with("restrict ssh-ed25519 AAAA"));
        assert_eq!(a, authorized_line("une clé").unwrap());
        assert_ne!(a, authorized_line("une autre").unwrap());
        assert!(!a.contains("une clé"));
    }

    #[test]
    fn failures_survive_the_trip_through_restic() {
        for e in [
            Error::Unreachable("port fermé".into()),
            Error::Changed {
                found: "SHA256:abc".into(),
            },
            Error::Refused,
        ] {
            let said = format!("subprocess ssh: {FAILED}{}\nFatal: EOF", code(&e));
            assert_eq!(read_failure(&said), Some(e));
        }
        assert_eq!(read_failure("Fatal: autre chose"), None);
    }

    #[test]
    fn secrets_are_never_printed() {
        let l = Login::Password("motdepasse".into());
        assert!(!format!("{l:?}").contains("motdepasse"));
    }
}
