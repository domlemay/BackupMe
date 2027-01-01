//! Comptes de l'ordinateur : savoir qui parle au service, et lancer un
//! programme avec les droits de cette personne plutôt que ceux du système.

use serde::{Deserialize, Serialize};
use std::{fs::File, io};

#[cfg(unix)]
mod unix;
#[cfg(unix)]
use unix as system;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as system;

/// Compte de l'ordinateur : numéro sous macOS et Linux, SID sous Windows.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Account(String);

/// Personne au bout d'une connexion, garantie par le système.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Caller {
    pub account: Account,
    /// Agit en ce moment avec les droits d'administrateur.
    pub admin: bool,
}

/// Programme lancé pour une personne. Il doit s'arrêter quand son entrée se ferme.
pub struct Worker {
    pub input: Option<File>,
    pub output: Option<File>,
    process: system::Process,
}

impl Worker {
    pub fn is_running(&mut self) -> bool {
        self.process.is_running()
    }

    /// Arrête le programme et tout ce qu'il a lancé.
    pub fn kill(&mut self) {
        self.process.kill();
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.kill();
    }
}

pub use system::{
    caller, current, drop_rights, is_trusted_server, on_battery, protect, run_as_admin, spawn,
    unprotect,
};

#[cfg(windows)]
pub use system::private_dir;

fn other(message: impl Into<String>) -> io::Error {
    io::Error::other(message.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protected_secrets_come_back() {
        let sealed = protect(b"cle").unwrap();
        assert_eq!(unprotect(&sealed).unwrap(), b"cle");
        assert_eq!(sealed.windows(3).any(|w| w == b"cle"), cfg!(unix));
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "demande un administrateur"]
    fn a_folder_prepared_by_someone_else_is_set_aside() {
        use std::{fs, process::Command};
        let base = std::env::temp_dir().join(format!("backupme-dossier-{}", std::process::id()));
        fs::create_dir_all(&base).unwrap();
        let dir = base.join("BackupMe");
        private_dir(&dir).unwrap();
        fs::write(dir.join("taches.json"), "a nous").unwrap();
        // Le sien est gardé, avec son contenu.
        private_dir(&dir).unwrap();
        assert!(dir.join("taches.json").exists());

        let me = format!("*{}", current().unwrap().0);
        let given = Command::new("icacls")
            .arg(&dir)
            .args(["/setowner", &me])
            .status()
            .unwrap();
        assert!(given.success());
        private_dir(&dir).unwrap();
        assert!(!dir.join("taches.json").exists());
        assert_eq!(fs::read_dir(&base).unwrap().count(), 2);
        fs::remove_dir_all(&base).unwrap();
    }

    /// Lance un programme pour soi-même, sans droit particulier.
    #[cfg(unix)]
    #[test]
    fn a_worker_talks_and_dies() {
        use std::io::{Read, Write};
        let me = current().unwrap();
        let mut w = spawn(&me, "/bin/cat".as_ref(), &[], false).unwrap();
        w.input.as_mut().unwrap().write_all(b"bonjour").unwrap();
        assert!(w.is_running());
        drop(w.input.take());
        let mut said = String::new();
        w.output.take().unwrap().read_to_string(&mut said).unwrap();
        assert_eq!(said, "bonjour");
        let mut w = spawn(&me, "/bin/cat".as_ref(), &[], false).unwrap();
        w.kill();
        assert!(!w.is_running());
    }
}
