//! Boucle d'écoute du canal local.

use crate::{
    platform,
    tasks::{Refusal, Tasks},
};
use backupme_account::Caller;
use backupme_core::{
    access, endpoint,
    protocol::{Command, ErrorCode, Request, Response, Status, MAX_REQUEST_BYTES, VERSION},
    restic::{default_binary, Restic},
    selftest,
};
use interprocess::local_socket::{prelude::*, Listener, Stream};
use std::{
    fs,
    io::{self, BufRead, BufReader, Read, Write},
    panic::{catch_unwind, AssertUnwindSafe},
    path::PathBuf,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex, TryLockError,
    },
    thread,
    time::{Duration, Instant},
};

const MAX_CONNECTIONS: usize = 32;

struct Service {
    started: Instant,
    restic: Restic,
    work_dir: PathBuf,
    /// Un seul travail lourd à la fois, pour ne pas ralentir l'ordinateur.
    job: Mutex<()>,
    connections: AtomicUsize,
    tasks: Tasks,
}

pub fn run() -> io::Result<()> {
    let data = platform::data_dir();
    let work_dir = data.join("travail");
    fs::create_dir_all(&work_dir)?;
    // Restes d'un essai interrompu par un arrêt brusque.
    for entry in fs::read_dir(&work_dir)?.flatten() {
        if entry.file_name().to_string_lossy().starts_with("essai-") {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
    let listener = platform::listen()?;
    eprintln!("BackupMe écoute sur {}", endpoint::path());
    let service = Arc::new(Service {
        started: Instant::now(),
        restic: Restic::new(default_binary()),
        work_dir,
        job: Mutex::new(()),
        connections: AtomicUsize::new(0),
        tasks: Tasks::load(&data, std::env::current_exe()?)?,
    });
    let worker = Arc::clone(&service);
    thread::spawn(move || {
        let work = AssertUnwindSafe(|| worker.tasks.work(&worker.job));
        // Sans cette boucle, le service répondrait encore sans plus rien
        // sauvegarder. Le système le relance quand il s'arrête sur une erreur.
        if catch_unwind(work).is_err() {
            std::process::exit(1);
        }
    });
    serve(listener, service);
    Ok(())
}

fn serve(listener: Listener, service: Arc<Service>) {
    for conn in listener.incoming() {
        let conn = match conn {
            Ok(c) => c,
            Err(e) => {
                eprintln!("Connexion refusée : {e}");
                // Évite une boucle à plein régime si l'erreur persiste.
                thread::sleep(Duration::from_millis(100));
                continue;
            }
        };
        if service.connections.fetch_add(1, Ordering::SeqCst) >= MAX_CONNECTIONS {
            service.connections.fetch_sub(1, Ordering::SeqCst);
            continue;
        }
        let service = Arc::clone(&service);
        thread::spawn(move || {
            struct Release<'a>(&'a AtomicUsize);
            impl Drop for Release<'_> {
                fn drop(&mut self) {
                    self.0.fetch_sub(1, Ordering::SeqCst);
                }
            }
            let _release = Release(&service.connections);
            if let Err(e) = answer(conn, &service) {
                eprintln!("Échange interrompu : {e}");
            }
        });
    }
}

fn answer(conn: Stream, service: &Service) -> io::Result<()> {
    // Un client muet ne doit pas garder une place. Non offert par les canaux Windows.
    #[cfg(unix)]
    conn.set_recv_timeout(Some(Duration::from_secs(10)))?;
    let mut conn = BufReader::new(conn);
    let mut line = Vec::new();
    conn.by_ref()
        .take(MAX_REQUEST_BYTES)
        .read_until(b'\n', &mut line)?;
    let caller = backupme_account::caller(conn.get_ref())?;
    let mut out = serde_json::to_vec(&service.handle(&line, &caller))?;
    out.push(b'\n');
    conn.get_mut().write_all(&out)?;
    conn.get_mut().flush()
}

impl Service {
    fn handle(&self, line: &[u8], caller: &Caller) -> Response {
        // La version se lit d'abord : une commande future doit donner « mauvaise version ».
        let version = serde_json::from_slice::<serde_json::Value>(line)
            .ok()
            .and_then(|v| v.get("version")?.as_u64());
        match version {
            Some(v) if v == u64::from(VERSION) => {}
            Some(v) => {
                return error(
                    ErrorCode::WrongVersion,
                    format!("le service parle la version {VERSION}, pas {v}"),
                )
            }
            None => return error(ErrorCode::BadRequest, "requête illisible"),
        }
        match serde_json::from_slice::<Request>(line) {
            Ok(r) => self.execute(r.command, caller),
            Err(_) => error(ErrorCode::BadRequest, "commande inconnue"),
        }
    }

    fn execute(&self, command: Command, caller: &Caller) -> Response {
        // Le compte vient du système, jamais de la requête.
        let me = &caller.account;
        let done = match command {
            Command::Tasks => Ok(()),
            Command::Enroll(e) => self.tasks.enroll(me, e),
            Command::Withdraw { id } => self.tasks.withdraw(me, &id),
            Command::Run { id } => self.tasks.request(me, &id),
            Command::Cancel { id } => {
                self.tasks.cancel(me, &id);
                Ok(())
            }
            Command::AllowOpenFiles { account, allow } => {
                if !caller.admin {
                    return error(ErrorCode::Refused, "réservé aux administrateurs");
                }
                self.tasks.allow_open_files(account, allow)
            }
            other => return self.examine(other),
        };
        match done {
            Ok(()) => Response::Tasks(self.tasks.list(me)),
            Err(Refusal::Invalid) => error(ErrorCode::BadRequest, "demande invalide"),
            Err(Refusal::Unknown) => error(ErrorCode::Refused, "sauvegarde inconnue"),
            Err(Refusal::Io(e)) => error(ErrorCode::Failed, e),
        }
    }

    /// Commandes qui ne concernent aucun compte.
    fn examine(&self, command: Command) -> Response {
        match command {
            Command::Status => Response::Status(Status {
                service_version: env!("CARGO_PKG_VERSION").to_owned(),
                restic_version: self.restic.version().ok(),
                uptime_seconds: self.started.elapsed().as_secs(),
                os: std::env::consts::OS.to_owned(),
            }),
            Command::CheckAccess => {
                self.exclusive(|| Response::Access(access::check(&self.restic, &self.work_dir)))
            }
            Command::SelfTest => {
                self.exclusive(|| Response::SelfTest(selftest::run(&self.restic, &self.work_dir)))
            }
            _ => error(ErrorCode::BadRequest, "commande inconnue"),
        }
    }

    fn exclusive(&self, job: impl FnOnce() -> Response) -> Response {
        let _guard = match self.job.try_lock() {
            Ok(guard) => guard,
            Err(TryLockError::Poisoned(p)) => p.into_inner(),
            Err(TryLockError::WouldBlock) => {
                return error(ErrorCode::Busy, "une vérification est déjà en cours")
            }
        };
        job()
    }
}

fn error(code: ErrorCode, message: impl Into<String>) -> Response {
    Response::Error {
        code,
        message: message.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(s: &Service, line: &[u8]) -> Response {
        let caller = Caller {
            account: backupme_account::current().unwrap(),
            admin: false,
        };
        s.handle(line, &caller)
    }

    fn service() -> Service {
        let dir = tempfile::tempdir().unwrap();
        Service {
            tasks: Tasks::load(dir.path(), "absent".into()).unwrap(),
            started: Instant::now(),
            restic: Restic::new("absent"),
            work_dir: std::env::temp_dir(),
            job: Mutex::new(()),
            connections: AtomicUsize::new(0),
        }
    }

    fn code(r: Response) -> ErrorCode {
        match r {
            Response::Error { code, .. } => code,
            other => panic!("erreur attendue, reçu {other:?}"),
        }
    }

    #[test]
    fn rejects_garbage_unknown_commands_and_other_versions() {
        let s = service();
        assert_eq!(code(ask(&s, b"")), ErrorCode::BadRequest);
        assert_eq!(code(ask(&s, b"\xff\xfe\n")), ErrorCode::BadRequest);
        assert_eq!(
            code(ask(&s, br#"{"version":2,"command":"format_disk"}"#)),
            ErrorCode::BadRequest
        );
        assert_eq!(
            code(ask(&s, br#"{"version":3,"command":"new_thing"}"#)),
            ErrorCode::WrongVersion
        );
    }

    #[test]
    fn only_an_administrator_grants_open_files() {
        let line =
            br#"{"version":2,"command":{"allow_open_files":{"account":"S-1-5","allow":true}}}"#;
        assert_eq!(code(ask(&service(), line)), ErrorCode::Refused);
    }

    #[test]
    fn only_one_self_test_at_a_time() {
        let s = service();
        let _running = s.job.lock().unwrap();
        assert_eq!(
            code(ask(&s, br#"{"version":2,"command":"self_test"}"#)),
            ErrorCode::Busy
        );
    }

    #[test]
    fn status_works_without_restic() {
        match ask(&service(), br#"{"version":2,"command":"status"}"#) {
            Response::Status(s) => assert_eq!(s.restic_version, None),
            other => panic!("{other:?}"),
        }
    }
}
