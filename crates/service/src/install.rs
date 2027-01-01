//! Installation du service auprès du système.
//!
//! Le programme est d'abord copié dans un dossier réservé à l'administrateur :
//! un service privilégié ne doit jamais lancer un fichier qu'un simple
//! utilisateur peut remplacer.

use crate::{platform, Result};
use backupme_core::restic;
#[cfg(unix)]
use std::process::Command;
use std::{
    fs,
    path::{Path, PathBuf},
};

#[cfg(windows)]
pub const WINDOWS_SERVICE_NAME: &str = "BackupMe";
#[cfg(target_os = "macos")]
const LABEL: &str = "app.backupme.service";

fn install_dir() -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(
            // Lancé par un installateur de 32 bits, `ProgramFiles` désigne un
            // autre dossier.
            std::env::var_os("ProgramW6432")
                .or_else(|| std::env::var_os("ProgramFiles"))
                .unwrap_or_else(|| "C:\\Program Files".into()),
        )
        // À part de la fenêtre, installée juste au-dessus.
        .join("BackupMe")
        .join("service")
    } else if cfg!(target_os = "macos") {
        "/Library/Application Support/BackupMe/bin".into()
    } else {
        "/usr/local/lib/backupme".into()
    }
}

fn exe(name: &str) -> String {
    format!("{name}{}", std::env::consts::EXE_SUFFIX)
}

/// Copie le service et restic, puis renvoie le chemin du service installé.
fn copy_programs() -> Result<PathBuf> {
    let dir = install_dir();
    fs::create_dir_all(&dir)?;
    let service = dir.join(exe("backupme-service"));
    replace(&std::env::current_exe()?, &service)?;
    replace(&restic::default_binary(), &dir.join(exe("backupme-restic")))?;
    // Ancien nom, jusqu'à la version 0.7.
    let old = if cfg!(windows) { dir.join("..") } else { dir };
    let _ = fs::remove_file(old.join(exe("restic")));
    Ok(service)
}

fn replace(from: &Path, to: &Path) -> Result<()> {
    if from == to {
        return Ok(());
    }
    // Copier à côté puis renommer : jamais de programme à moitié écrit.
    let temp = to.with_extension("nouveau");
    fs::copy(from, &temp).map_err(|e| format!("{} : {e}", from.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::{chown, PermissionsExt};
        chown(&temp, Some(0), Some(0))?;
        fs::set_permissions(&temp, fs::Permissions::from_mode(0o755))?;
    }
    fs::rename(&temp, to)?;
    Ok(())
}

#[cfg(unix)]
fn command(program: &str, args: &[&str]) -> Result<()> {
    let out = Command::new(program).args(args).output()?;
    if out.status.success() {
        return Ok(());
    }
    Err(format!(
        "{program} {} : {}{}",
        args.join(" "),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
    .into())
}

#[cfg(unix)]
fn private_data_dir() -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let dir = platform::system_data_dir();
    fs::create_dir_all(&dir)?;
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))?;
    Ok(())
}

#[cfg(target_os = "linux")]
const UNIT_PATH: &str = "/etc/systemd/system/backupme.service";

#[cfg(target_os = "linux")]
pub fn install() -> Result<()> {
    let _ = command("systemctl", &["stop", "backupme.service"]);
    let service = copy_programs()?;
    private_data_dir()?;
    let unit = format!(
        "[Unit]\nDescription=BackupMe\n\n[Service]\nExecStart={} run\nRestart=on-failure\n\
         RestartSec=5\nStateDirectory=backupme\nStateDirectoryMode=0700\n\
         RuntimeDirectory=backupme\nNoNewPrivileges=yes\n\
         ProtectKernelTunables=yes\nProtectKernelModules=yes\nProtectControlGroups=yes\n\
         RestrictSUIDSGID=yes\nLockPersonality=yes\n\n\
         [Install]\nWantedBy=multi-user.target\n",
        service.display()
    );
    fs::write(UNIT_PATH, unit)?;
    command("systemctl", &["daemon-reload"])?;
    command("systemctl", &["enable", "--now", "backupme.service"])
}

#[cfg(target_os = "linux")]
pub fn uninstall() -> Result<()> {
    command("systemctl", &["disable", "--now", "backupme.service"])?;
    fs::remove_file(UNIT_PATH)?;
    command("systemctl", &["daemon-reload"])?;
    fs::remove_dir_all(install_dir())?;
    Ok(())
}

#[cfg(target_os = "macos")]
fn plist_path() -> PathBuf {
    format!("/Library/LaunchDaemons/{LABEL}.plist").into()
}

#[cfg(target_os = "macos")]
pub fn install() -> Result<()> {
    let _ = command("launchctl", &["bootout", &format!("system/{LABEL}")]);
    let service = copy_programs()?;
    private_data_dir()?;
    let plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>{LABEL}</string>
  <key>ProgramArguments</key>
  <array><string>{}</string><string>run</string></array>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><dict><key>SuccessfulExit</key><false/></dict>
  <key>ProcessType</key><string>Standard</string>
  <key>StandardErrorPath</key><string>/Library/Logs/BackupMe.log</string>
</dict>
</plist>
"#,
        service.display()
    );
    let path = plist_path();
    fs::write(&path, plist)?;
    let path = path.to_string_lossy();
    // Juste après un arrêt, launchd peut refuser un court moment.
    let mut tries = 0;
    loop {
        match command("launchctl", &["bootstrap", "system", &path]) {
            Ok(()) => return Ok(()),
            Err(e) if tries >= 5 => return Err(e),
            Err(_) => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_secs(1));
            }
        }
    }
}

#[cfg(target_os = "macos")]
pub fn uninstall() -> Result<()> {
    command("launchctl", &["bootout", &format!("system/{LABEL}")])?;
    fs::remove_file(plist_path())?;
    fs::remove_dir_all(install_dir())?;
    Ok(())
}

#[cfg(windows)]
pub fn install() -> Result<()> {
    use std::ffi::OsString;
    use windows_service::{
        service::{
            ServiceAccess, ServiceAction, ServiceActionType, ServiceErrorControl,
            ServiceFailureActions, ServiceFailureResetPeriod, ServiceInfo, ServiceStartType,
            ServiceType,
        },
        service_manager::{ServiceManager, ServiceManagerAccess},
    };
    let manager = ServiceManager::local_computer(
        None::<&str>,
        ServiceManagerAccess::CONNECT | ServiceManagerAccess::CREATE_SERVICE,
    )?;
    if let Ok(old) = manager.open_service(WINDOWS_SERVICE_NAME, stop_access()) {
        stop(&old)?;
    }
    let service = copy_programs()?;
    backupme_account::private_dir(&platform::system_data_dir())?;
    let info = ServiceInfo {
        name: WINDOWS_SERVICE_NAME.into(),
        display_name: "BackupMe".into(),
        service_type: ServiceType::OWN_PROCESS,
        start_type: ServiceStartType::AutoStart,
        error_control: ServiceErrorControl::Normal,
        executable_path: service,
        launch_arguments: vec![OsString::from("windows-service")],
        dependencies: vec![],
        account_name: None,
        account_password: None,
    };
    let access = ServiceAccess::START | ServiceAccess::CHANGE_CONFIG;
    let handle = match manager.open_service(WINDOWS_SERVICE_NAME, access) {
        Ok(existing) => {
            existing.change_config(&info)?;
            existing
        }
        Err(_) => manager.create_service(&info, access)?,
    };
    // Comme sous macOS et Linux, un arrêt imprévu relance le service.
    let again = ServiceAction {
        action_type: ServiceActionType::Restart,
        delay: std::time::Duration::from_secs(5),
    };
    handle.update_failure_actions(ServiceFailureActions {
        reset_period: ServiceFailureResetPeriod::After(std::time::Duration::from_secs(86_400)),
        reboot_msg: None,
        command: None,
        actions: Some(vec![again; 3]),
    })?;
    handle.start::<&str>(&[])?;
    Ok(())
}

#[cfg(windows)]
fn stop_access() -> windows_service::service::ServiceAccess {
    use windows_service::service::ServiceAccess;
    ServiceAccess::STOP | ServiceAccess::QUERY_STATUS | ServiceAccess::DELETE
}

#[cfg(windows)]
fn stop(service: &windows_service::service::Service) -> Result<()> {
    use std::{thread::sleep, time::Duration};
    use windows_service::service::ServiceState;
    if service.query_status()?.current_state != ServiceState::Stopped {
        service.stop()?;
    }
    for _ in 0..50 {
        if service.query_status()?.current_state == ServiceState::Stopped {
            // Laisse au processus le temps de libérer son fichier.
            sleep(Duration::from_millis(500));
            return Ok(());
        }
        sleep(Duration::from_millis(200));
    }
    Err("le service ne s'arrête pas".into())
}

#[cfg(windows)]
pub fn uninstall() -> Result<()> {
    use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};
    let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT)?;
    let service = manager.open_service(WINDOWS_SERVICE_NAME, stop_access())?;
    stop(&service)?;
    service.delete()?;
    // Impossible si la commande est lancée depuis ce même dossier.
    if let Err(e) = fs::remove_dir_all(install_dir()) {
        eprintln!(
            "Dossier à effacer à la main : {} ({e})",
            install_dir().display()
        );
    }
    Ok(())
}
