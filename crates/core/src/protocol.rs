//! Messages échangés entre la fenêtre et le service : une ligne JSON par message.
//!
//! Le service tourne avec des droits élevés. Aucune requête ne doit donc
//! accepter un chemin ou une commande tant que l'identité de l'appelant
//! n'est pas vérifiée.

use serde::{Deserialize, Serialize};

pub const VERSION: u32 = 1;
/// Taille maximale d'une requête, pour qu'un client ne puisse pas remplir la mémoire.
pub const MAX_REQUEST_BYTES: u64 = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Command {
    Status,
    SelfTest,
    CheckAccess,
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
    Error { code: ErrorCode, message: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    BadRequest,
    WrongVersion,
    Busy,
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
            version: 1,
            command: Command::SelfTest,
        };
        assert_eq!(
            serde_json::to_string(&r).unwrap(),
            r#"{"version":1,"command":"self_test"}"#
        );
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
