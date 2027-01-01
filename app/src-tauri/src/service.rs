//! Lien entre la fenêtre et le service : quelles sauvegardes lui sont confiées,
//! et son installation.

use backupme_account::run_as_admin;
use backupme_core::{
    alerts::{alerts, Alert, Space},
    backups::{Backup, Backups, Error},
    client,
    protocol::{Command, Enrollment, ErrorCode, Response, Secret, Task, TaskList, TaskState},
    schedule::Schedule,
    settings::Preferences,
};
use serde::Serialize;
use std::{collections::HashSet, path::PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Link {
    Ready,
    /// Installé, mais d'une autre version que la fenêtre.
    Outdated,
    /// Absent ou arrêté.
    Missing,
}

#[derive(Debug, Clone, Serialize)]
pub struct Row {
    #[serde(flatten)]
    pub backup: Backup,
    pub alerts: Vec<Alert>,
    pub space: Option<Space>,
    /// Confiée au service. Sinon, elle se lance seulement depuis la fenêtre.
    pub managed: bool,
    pub next: Option<jiff::Timestamp>,
    pub state: Option<TaskState>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Overview {
    pub backups: Vec<Row>,
    pub service: Link,
    pub open_files: bool,
    pub preferences: Preferences,
    pub os: &'static str,
}

fn other(e: impl std::fmt::Display) -> Error {
    Error::Other {
        detail: e.to_string(),
    }
}

pub fn ask(c: Command) -> Result<TaskList, Error> {
    match client::call(c).map_err(other)? {
        Response::Tasks(t) => Ok(t),
        Response::Error { message, .. } => Err(other(message)),
        _ => Err(other("réponse inattendue du service")),
    }
}

fn link() -> (Link, Option<TaskList>) {
    match client::call(Command::Tasks) {
        Ok(Response::Tasks(t)) => {
            let same = matches!(
                client::call(Command::Status),
                Ok(Response::Status(s)) if s.service_version == env!("CARGO_PKG_VERSION")
            );
            (if same { Link::Ready } else { Link::Outdated }, Some(t))
        }
        Ok(Response::Error {
            code: ErrorCode::WrongVersion | ErrorCode::BadRequest,
            ..
        }) => (Link::Outdated, None),
        _ => (Link::Missing, None),
    }
}

/// Le service installé est d'une autre version que la fenêtre.
pub fn outdated() -> bool {
    link().0 == Link::Outdated
}

/// Le service fait une sauvegarde, ou va en commencer une.
pub fn is_working() -> bool {
    ask(Command::Tasks).is_ok_and(|l| {
        l.tasks
            .iter()
            .any(|t| matches!(t.state, TaskState::Running { .. } | TaskState::Queued))
    })
}

/// Horaire à confier : une sauvegarde suspendue reste lançable à la main.
fn wanted(b: &Backup) -> Schedule {
    if b.options.paused {
        Schedule::Manual
    } else {
        b.options.schedule
    }
}

/// Met le service d'accord avec la liste de la personne. `renew` lui redonne
/// la clé d'une sauvegarde, après qu'elle a changé.
fn sync(all: &Backups, mine: &[Backup], mut known: TaskList, renew: Option<&str>) -> TaskList {
    let ids: HashSet<&str> = mine.iter().map(|b| b.id.as_str()).collect();
    let mut last = None;
    for t in known.tasks.iter().filter(|t| !ids.contains(t.id.as_str())) {
        last = ask(Command::Withdraw { id: t.id.clone() }).ok().or(last);
    }
    for b in mine {
        let schedule = wanted(b);
        let same = known
            .tasks
            .iter()
            .any(|t| t.id == b.id && t.schedule == schedule);
        if same && renew != Some(&b.id) {
            continue;
        }
        // Sans clé dans le trousseau, la fenêtre demandera le mot de passe.
        let Some(key) = all.computer_key(b) else {
            continue;
        };
        let e = Enrollment {
            id: b.id.clone(),
            data_dir: all.dir().to_owned(),
            key: Secret(key),
            schedule,
        };
        last = ask(Command::Enroll(e)).ok().or(last);
    }
    if let Some(l) = last {
        known = l;
    }
    known
}

pub fn overview(all: &Backups, renew: Option<&str>) -> Result<Overview, Error> {
    let backups = all.list()?;
    let preferences = all.preferences()?;
    let (service, tasks) = link();
    let tasks = tasks.map(|t| sync(all, &backups, t, renew));
    let now = jiff::Timestamp::now();
    let find = |id: &str| -> Option<&Task> { tasks.as_ref()?.tasks.iter().find(|t| t.id == id) };
    Ok(Overview {
        backups: backups
            .into_iter()
            .map(|b| {
                let space = b.space();
                let task = find(&b.id);
                Row {
                    alerts: alerts(&b, &preferences, space, now),
                    space,
                    managed: task.is_some(),
                    next: task.and_then(|t| t.next),
                    state: task.map(|t| t.state.clone()),
                    backup: b,
                }
            })
            .collect(),
        service,
        open_files: tasks.as_ref().is_some_and(|t| t.open_files),
        preferences,
        os: std::env::consts::OS,
    })
}

/// Programme du service livré avec la fenêtre.
fn bundled() -> Result<PathBuf, Error> {
    let name = format!("backupme-service{}", std::env::consts::EXE_SUFFIX);
    let path = std::env::current_exe().map_err(other)?.with_file_name(name);
    if path.is_file() {
        Ok(path)
    } else {
        Err(other(format!("{} est introuvable", path.display())))
    }
}

pub fn install() -> Result<(), Error> {
    run_as_admin(&bundled()?, &["install"]).map_err(other)
}

pub fn uninstall() -> Result<(), Error> {
    run_as_admin(&bundled()?, &["uninstall"]).map_err(other)
}

pub fn allow_open_files(allow: bool) -> Result<(), Error> {
    let me = ask(Command::Tasks)?.account;
    let me = serde_json::to_value(&me).map_err(other)?;
    let command = if allow {
        "allow-open-files"
    } else {
        "deny-open-files"
    };
    run_as_admin(&bundled()?, &[command, me.as_str().unwrap_or_default()]).map_err(other)
}
