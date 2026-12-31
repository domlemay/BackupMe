use crate::{other, Account, Caller, Worker};
use interprocess::local_socket::{traits::StreamCommon, Stream};
use std::{
    ffi::{CStr, CString, OsString},
    fs::File,
    io,
    os::{fd::OwnedFd, unix::ffi::OsStringExt, unix::process::CommandExt},
    path::Path,
    process::{Child, Command, Stdio},
    time::Duration,
};

fn effective_uid() -> u32 {
    // SAFETY: cet appel ne peut pas échouer.
    unsafe { libc::geteuid() }
}

pub fn current() -> io::Result<Account> {
    Ok(Account(effective_uid().to_string()))
}

pub fn caller(conn: &Stream) -> io::Result<Caller> {
    let uid = conn
        .peer_creds()?
        .euid()
        .ok_or_else(|| other("compte inconnu"))?;
    Ok(Caller {
        account: Account(uid.to_string()),
        admin: uid == 0,
    })
}

/// Vrai si l'autre bout appartient au système, ou à soi-même pour les essais.
pub fn is_trusted_server(conn: &Stream) -> io::Result<bool> {
    let uid = conn.peer_creds()?.euid();
    Ok(uid == Some(0) || uid == Some(effective_uid()))
}

pub struct Process(Child);

impl Process {
    pub fn is_running(&mut self) -> bool {
        matches!(self.0.try_wait(), Ok(None))
    }

    pub fn kill(&mut self) {
        if !self.is_running() {
            return;
        }
        // SAFETY: le programme dirige son propre groupe, et n'a pas encore été attendu.
        unsafe { libc::kill(-(self.0.id() as i32), libc::SIGTERM) };
        for _ in 0..20 {
            if !self.is_running() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        // SAFETY: même groupe que plus haut.
        unsafe { libc::kill(-(self.0.id() as i32), libc::SIGKILL) };
        let _ = self.0.wait();
    }
}

/// Lance `program` pour `account`. Le programme reçoit d'abord le numéro du
/// compte, et doit aussitôt appeler `drop_rights`, sauf si c'est déjà le sien.
pub fn spawn(
    account: &Account,
    program: &Path,
    args: &[&str],
    _open_files: bool,
) -> io::Result<Worker> {
    let mut c = Command::new(program);
    c.args(args);
    if *account != current()? {
        if effective_uid() != 0 {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        c.arg(&account.0);
    }
    let mut child = c
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .process_group(0)
        .spawn()?;
    let file = |fd: OwnedFd| File::from(fd);
    Ok(Worker {
        input: child.stdin.take().map(|s| file(s.into())),
        output: child.stdout.take().map(|s| file(s.into())),
        process: Process(child),
    })
}

/// Prend définitivement les droits du compte `id`. À appeler avant tout autre
/// travail, quand le programme n'a qu'un fil.
pub fn drop_rights(id: &str) -> io::Result<()> {
    let uid: libc::uid_t = id.parse().map_err(|_| other("compte invalide"))?;
    let mut buffer = vec![0 as libc::c_char; 16 * 1024];
    // SAFETY: `passwd` accepte des zéros, et sera rempli par getpwuid_r.
    let mut entry: libc::passwd = unsafe { std::mem::zeroed() };
    let mut found = std::ptr::null_mut();
    // SAFETY: tous les pointeurs visent des variables vivantes, avec la bonne taille.
    let code = unsafe {
        libc::getpwuid_r(
            uid,
            &mut entry,
            buffer.as_mut_ptr(),
            buffer.len(),
            &mut found,
        )
    };
    if code != 0 {
        return Err(io::Error::from_raw_os_error(code));
    }
    if found.is_null() {
        return Err(other("ce compte n'existe plus"));
    }
    // SAFETY: getpwuid_r a réussi : ces textes sont valides tant que `buffer` vit.
    let (name, home) = unsafe {
        (
            CString::from(CStr::from_ptr(entry.pw_name)),
            CStr::from_ptr(entry.pw_dir).to_bytes().to_vec(),
        )
    };
    let gid = entry.pw_gid;
    let check = |code: libc::c_int| {
        if code == 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    };
    // Dans cet ordre : une fois le compte changé, les groupes ne peuvent plus l'être.
    // SAFETY: `name` est un texte valide, et les autres arguments sont des nombres.
    unsafe {
        check(libc::initgroups(name.as_ptr(), gid as _))?;
        check(libc::setgid(gid))?;
        check(libc::setuid(uid))?;
        if uid != 0 && libc::setuid(0) == 0 {
            return Err(other("les droits du système n'ont pas été rendus"));
        }
    }
    std::env::set_var("HOME", OsString::from_vec(home));
    let name = name.to_string_lossy().into_owned();
    std::env::set_var("USER", &name);
    std::env::set_var("LOGNAME", &name);
    Ok(())
}

/// Sous macOS et Linux, un secret du service est protégé par les droits de son
/// fichier, réservé au système.
pub fn protect(secret: &[u8]) -> io::Result<Vec<u8>> {
    Ok(secret.to_vec())
}

pub fn unprotect(sealed: &[u8]) -> io::Result<Vec<u8>> {
    Ok(sealed.to_vec())
}

pub fn on_battery() -> bool {
    false
}

/// Lance un programme après l'accord d'un administrateur, demandé par le
/// système, et attend sa fin. Rend son message en cas d'échec.
pub fn run_as_admin(program: &Path, args: &[&str]) -> io::Result<()> {
    #[cfg(target_os = "macos")]
    let mut c = {
        let quote = |s: &str| format!("'{}'", s.replace('\'', r"'\''"));
        let line = std::iter::once(program.to_str().ok_or(io::ErrorKind::InvalidInput)?)
            .chain(args.iter().copied())
            .map(quote)
            .collect::<Vec<_>>()
            .join(" ");
        let text = line.replace('\\', r"\\").replace('"', "\\\"");
        let mut c = Command::new("/usr/bin/osascript");
        c.arg("-e").arg(format!(
            "do shell script \"{text}\" with administrator privileges"
        ));
        c
    };
    #[cfg(not(target_os = "macos"))]
    let mut c = {
        let mut c = Command::new("pkexec");
        c.arg(program).args(args);
        c
    };
    let out = c.stdin(Stdio::null()).output()?;
    if out.status.success() {
        return Ok(());
    }
    Err(other(String::from_utf8_lossy(&out.stderr).trim()))
}
