//! Service de BackupMe : tourne en arrière-plan, même sans session ouverte.

mod install;
mod platform;
mod server;
mod tasks;
mod worker;

use backupme_core::{
    access, client,
    protocol::{Command, Response},
    restic::{default_binary, Restic},
    selftest,
};
use std::process::ExitCode;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const HELP: &str = "\
Utilisation : backupme-service <commande>

  run            lance le service dans ce terminal
  install        installe et démarre le service (droits administrateur)
  uninstall      arrête et retire le service (droits administrateur)

  status         interroge le service
  selftest       demande au service un essai complet sur un dossier témoin
  access         demande au service quels dossiers il peut lire
  tasks          montre vos sauvegardes confiées au service

  allow-open-files <compte>   permet à ce compte de lire les fichiers ouverts
  deny-open-files <compte>    retire cette permission (Windows, administrateur)

  selftest-local fait l'essai sans passer par le service
  access-local   vérifie l'accès sans passer par le service";

fn main() -> ExitCode {
    let arg = std::env::args().nth(1).unwrap_or_default();
    match dispatch(&arg) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("Erreur : {e}");
            ExitCode::FAILURE
        }
    }
}

fn dispatch(arg: &str) -> Result<bool> {
    match arg {
        "run" => server::run()?,
        // Réservé au gestionnaire de services de Windows.
        #[cfg(windows)]
        "windows-service" => platform::run_as_windows_service()?,
        "install" => install::install()?,
        "uninstall" => install::uninstall()?,
        "status" => return print(client::call(Command::Status)?),
        "selftest" => return print(client::call(Command::SelfTest)?),
        "access" => return print(client::call(Command::CheckAccess)?),
        "tasks" => return print(client::call(Command::Tasks)?),
        "allow-open-files" | "deny-open-files" => {
            let account = std::env::args().nth(2).ok_or("compte manquant")?;
            return print(client::call(Command::AllowOpenFiles {
                account: serde_json::from_value(account.into())?,
                allow: arg == "allow-open-files",
            })?);
        }
        // Réservé au service, qui le lance pour chaque sauvegarde.
        "worker" => worker::run(std::env::args().nth(2))?,
        // Réservé à restic, qui joint ainsi un serveur SFTP.
        backupme_core::server::BRIDGE_ARG => std::process::exit(backupme_core::server::bridge()),
        "selftest-local" => {
            let report = selftest::run(&Restic::new(default_binary()), &std::env::temp_dir());
            return print(Response::SelfTest(report));
        }
        "access-local" => {
            let report = access::check(&Restic::new(default_binary()), &std::env::temp_dir());
            return print(Response::Access(report));
        }
        _ => {
            println!("{HELP}");
            return Ok(matches!(arg, "" | "help" | "--help" | "-h"));
        }
    }
    Ok(true)
}

fn print(response: Response) -> Result<bool> {
    println!("{}", serde_json::to_string_pretty(&response)?);
    Ok(match response {
        Response::Error { .. } => false,
        Response::SelfTest(r) => r.ok,
        _ => true,
    })
}
