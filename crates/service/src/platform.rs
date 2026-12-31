//! Ce qui change d'un système à l'autre : dossiers et droits du canal local.

use backupme_core::endpoint;
use interprocess::local_socket::{Listener, ListenerOptions};
use std::{io, path::PathBuf};

/// Données du service. `BACKUPME_DATA` remplace l'emplacement pour les essais.
pub fn data_dir() -> PathBuf {
    std::env::var_os("BACKUPME_DATA").map_or_else(system_data_dir, PathBuf::from)
}

pub fn system_data_dir() -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(std::env::var_os("ProgramData").unwrap_or_else(|| "C:\\ProgramData".into()))
            .join("BackupMe")
    } else if cfg!(target_os = "macos") {
        "/Library/Application Support/BackupMe/data".into()
    } else {
        "/var/lib/backupme".into()
    }
}

#[cfg(unix)]
pub fn listen() -> io::Result<Listener> {
    use std::{fs, os::unix::fs::PermissionsExt, path::Path};
    let path = endpoint::path();
    let path = Path::new(&path);
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let listener = ListenerOptions::new()
        .name(endpoint::name()?)
        .try_overwrite(true)
        .create_sync()?;
    // Tous les comptes peuvent interroger le service : les commandes actuelles
    // n'acceptent aucun chemin et ne nomment aucun compte. À resserrer avant
    // d'ajouter une commande qui lit ou écrit des fichiers d'utilisateur.
    fs::set_permissions(path, fs::Permissions::from_mode(0o666))?;
    Ok(listener)
}

#[cfg(windows)]
pub fn listen() -> io::Result<Listener> {
    use interprocess::os::windows::{
        local_socket::ListenerOptionsExt, security_descriptor::SecurityDescriptor,
    };
    // Contrôle total au système et aux administrateurs, échange permis aux
    // comptes locaux connectés, refus aux connexions venant du réseau.
    let sddl = widestring::u16cstr!("D:P(D;;GA;;;NU)(A;;GA;;;SY)(A;;GA;;;BA)(A;;GRGW;;;IU)");
    ListenerOptions::new()
        .name(endpoint::name()?)
        .security_descriptor(SecurityDescriptor::deserialize(sddl)?)
        .create_sync()
}

#[cfg(windows)]
pub use windows_impl::run_as_windows_service;

#[cfg(windows)]
mod windows_impl {
    use crate::{install::WINDOWS_SERVICE_NAME, server};
    use std::{ffi::OsString, sync::mpsc, thread, time::Duration};
    use windows_service::{
        define_windows_service,
        service::{
            ServiceControl, ServiceControlAccept, ServiceExitCode, ServiceState, ServiceStatus,
            ServiceType,
        },
        service_control_handler::{self, ServiceControlHandlerResult},
        service_dispatcher,
    };

    define_windows_service!(ffi_main, service_main);

    pub fn run_as_windows_service() -> windows_service::Result<()> {
        service_dispatcher::start(WINDOWS_SERVICE_NAME, ffi_main)
    }

    fn service_main(_: Vec<OsString>) {
        let _ = supervise();
    }

    fn supervise() -> windows_service::Result<()> {
        let (tx, rx) = mpsc::channel::<u32>();
        let stop = tx.clone();
        let handle =
            service_control_handler::register(WINDOWS_SERVICE_NAME, move |event| match event {
                ServiceControl::Stop | ServiceControl::Shutdown => {
                    let _ = stop.send(0);
                    ServiceControlHandlerResult::NoError
                }
                ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
                _ => ServiceControlHandlerResult::NotImplemented,
            })?;
        let status = |state, accept, code| ServiceStatus {
            service_type: ServiceType::OWN_PROCESS,
            current_state: state,
            controls_accepted: accept,
            exit_code: ServiceExitCode::Win32(code),
            checkpoint: 0,
            wait_hint: Duration::ZERO,
            process_id: None,
        };
        thread::spawn(move || {
            let code = match server::run() {
                Ok(()) => 0,
                Err(e) => e.raw_os_error().map_or(1, |c| c as u32),
            };
            let _ = tx.send(code);
        });
        handle.set_service_status(status(
            ServiceState::Running,
            ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN,
            0,
        ))?;
        let code = rx.recv().unwrap_or(1);
        handle.set_service_status(status(
            ServiceState::Stopped,
            ServiceControlAccept::empty(),
            code,
        ))
    }
}
