//! Adresse du canal local. `BACKUPME_ENDPOINT` la remplace pour les essais.

use interprocess::local_socket::{prelude::*, GenericFilePath, Name};
use std::io;

#[cfg(windows)]
const DEFAULT: &str = r"\\.\pipe\backupme-service";
#[cfg(target_os = "macos")]
const DEFAULT: &str = "/var/run/backupme/service.sock";
#[cfg(all(unix, not(target_os = "macos")))]
const DEFAULT: &str = "/run/backupme/service.sock";

pub fn path() -> String {
    std::env::var("BACKUPME_ENDPOINT").unwrap_or_else(|_| DEFAULT.to_owned())
}

pub fn name() -> io::Result<Name<'static>> {
    path().to_fs_name::<GenericFilePath>()
}
