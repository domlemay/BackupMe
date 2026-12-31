//! Messages échangés entre la fenêtre et le service : une ligne JSON par message.
//!
//! Le service tourne avec des droits élevés. Une requête qui vise des fichiers
//! ne vaut que pour le compte de l'appelant, et le travail se fait avec les
//! droits de ce compte.

use crate::{restic::Progress, schedule::Schedule};
use backupme_account::Account;
use serde::{Deserialize, Serialize};
use std::{fmt, path::PathBuf};

pub const VERSION: u32 = 2;
/// Taille maximale d'une requête, pour qu'un client ne puisse pas remplir la mémoire.
pub const MAX_REQUEST_BYTES: u64 = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Command {
    Status,
    SelfTest,
    CheckAccess,
    /// Tâches de l'appelant. Les commandes suivantes rendent la même liste.
    Tasks,
    /// Confie une sauvegarde au service, ou change son horaire.
    Enroll(Enrollment),
    Withdraw {
        id: String,
    },
    /// Lance une sauvegarde confiée, sans attendre sa fin.
    Run {
        id: String,
    },
    Cancel {
        id: String,
    },
    /// Permet à un compte de lire les fichiers ouverts. Réservé aux
    /// administrateurs. Windows seulement.
    AllowOpenFiles {
        account: Account,
        allow: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Enrollment {
    pub id: String,
    /// Dossier des réglages de l'appelant, lu avec ses droits.
    pub data_dir: PathBuf,
    pub key: Secret,
    pub schedule: Schedule,
}

/// Texte qui ne s'affiche jamais dans un journal.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Secret(pub String);

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret")
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TaskList {
    pub tasks: Vec<Task>,
    /// Ce compte peut lire les fichiers ouverts.
    pub open_files: bool,
    pub account: Account,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    pub schedule: Schedule,
    /// Prochain lancement prévu.
    pub next: Option<jiff::Timestamp>,
    pub state: TaskState,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TaskState {
    Idle,
    /// Attend la fin d'un autre travail.
    Queued,
    Running {
        progress: Option<Progress>,
    },
    /// Nouvel essai prévu à `next`, après un échec ou un report.
    Retrying,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Request {
    pub version: u32,
    pub command: Command,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Response {
    Status(Status),
    SelfTest(SelfTestReport),
    Access(AccessReport),
    Tasks(TaskList),
    Error { code: ErrorCode, message: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    BadRequest,
    WrongVersion,
    Busy,
    /// L'appelant n'a pas le droit de demander cela.
    Refused,
    /// Le service n'a pas pu garder la demande.
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Status {
    pub service_version: String,
    pub restic_version: Option<String>,
    pub uptime_seconds: u64,
    pub os: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    Prepare,
    CreateRepository,
    Backup,
    Verify,
    RejectWrongPassword,
    Restore,
    Compare,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StepResult {
    pub step: Step,
    pub ok: bool,
    pub millis: u64,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SelfTestReport {
    pub ok: bool,
    pub files: u64,
    pub bytes: u64,
    pub steps: Vec<StepResult>,
}

/// Nombre de dossiers lisibles ou refusés, sans nommer les comptes de l'ordinateur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderAccess {
    pub folder: String,
    pub readable: u32,
    pub denied: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccessReport {
    pub folders: Vec<FolderAccess>,
    /// Même vérification faite par restic. macOS seulement, où l'accès
    /// s'accorde programme par programme.
    pub engine: Option<Vec<FolderAccess>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_format_is_stable() {
        let r = Request {
            version: 2,
            command: Command::SelfTest,
        };
        assert_eq!(
            serde_json::to_string(&r).unwrap(),
            r#"{"version":2,"command":"self_test"}"#
        );
        assert_eq!(
            serde_json::to_string(&Command::Run { id: "a".into() }).unwrap(),
            r#"{"run":{"id":"a"}}"#
        );
        assert!(!format!("{:?}", Secret("motdepasse".into())).contains("mot"));
        let e = Response::Error {
            code: ErrorCode::Busy,
            message: "x".into(),
        };
        assert_eq!(
            serde_json::to_string(&e).unwrap(),
            r#"{"type":"error","code":"busy","message":"x"}"#
        );
    }
}
