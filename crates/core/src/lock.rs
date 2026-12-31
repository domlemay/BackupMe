//! Verrou entre la fenêtre et le service, tenu par un fichier.

use std::{
    fs::{File, TryLockError},
    io,
};

/// Se libère en disparaissant. Fermer le fichier ne suffit pas toujours : sous
/// macOS et Linux, un programme lancé au même instant par un autre fil hérite
/// du verrou et le garderait un moment.
#[derive(Debug)]
pub(crate) struct Lock(File);

impl Lock {
    pub fn wait(f: File) -> io::Result<Self> {
        f.lock()?;
        Ok(Self(f))
    }

    /// `None` si un autre le tient.
    pub fn attempt(f: File) -> io::Result<Option<Self>> {
        match f.try_lock() {
            Ok(()) => Ok(Some(Self(f))),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(e)) => Err(e),
        }
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        // La fermeture du fichier reste le dernier recours.
        let _ = self.0.unlock();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_released_even_when_another_program_inherited_it() {
        let d = tempfile::tempdir().unwrap();
        let open = || File::create(d.path().join("verrou")).unwrap();
        let lock = Lock::attempt(open()).unwrap().unwrap();
        assert!(Lock::attempt(open()).unwrap().is_none());
        // Comme la copie que reçoit un programme en train de démarrer.
        let inherited = lock.0.try_clone().unwrap();
        drop(lock);
        assert!(Lock::attempt(open()).unwrap().is_some());
        drop(inherited);
    }
}
