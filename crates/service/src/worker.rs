//! Sauvegarde faite avec les droits d'une personne.
//!
//! Le service lance ce même programme pour chaque sauvegarde. Tout ce qui lit
//! ou écrit des fichiers choisis par quelqu'un se passe ici, jamais dans le
//! processus qui a les droits du système.

use crate::Result;
use backupme_core::{
    backups::{Backups, Error, Launch, Secrets},
    protocol::Secret,
    restic::{bundled_binary, Progress, Restic},
};
use serde::{Deserialize, Serialize};
use std::{
    io::{self, BufRead, Read, Write},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
};

#[derive(Debug, Serialize, Deserialize)]
pub struct Job {
    pub id: String,
    pub data_dir: PathBuf,
    pub key: Secret,
    pub scheduled: bool,
    pub open_files: bool,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Report {
    Progress(Progress),
    Finished(Option<Error>),
}

/// La seule clé que ce travail doit connaître.
struct OneKey(String, String);

impl Secrets for OneKey {
    fn set(&self, _: &str, _: &str) -> std::result::Result<(), String> {
        Err("lecture seule".into())
    }
    fn get(&self, id: &str) -> Option<String> {
        (id == self.0).then(|| self.1.clone())
    }
    fn delete(&self, _: &str) {}
}

pub fn run(account: Option<String>) -> Result<()> {
    // Avant toute lecture : la suite ne doit jamais avoir les droits du système.
    if let Some(id) = account {
        backupme_account::drop_rights(&id)?;
    }
    let mut line = Vec::new();
    io::stdin().lock().read_until(b'\n', &mut line)?;
    let job: Job = serde_json::from_slice(&line)?;
    drop(line);

    // L'entrée fermée veut dire : arrêter. C'est aussi ce qui arrive si le
    // service disparaît.
    let cancel = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&cancel);
    thread::spawn(move || {
        let _ = io::stdin().lock().read(&mut [0]);
        flag.store(true, Ordering::Relaxed);
    });

    let app = Backups::new(
        job.data_dir,
        home(),
        Restic::new(bundled_binary()),
        Box::new(OneKey(job.id.clone(), job.key.0)),
    );
    let launch = Launch {
        password: None,
        scheduled: job.scheduled,
        open_files: job.open_files,
    };
    let result = app.run(&job.id, launch, &cancel, &mut |p| {
        let _ = say(&Report::Progress(p));
    });
    say(&Report::Finished(result.err()))?;
    Ok(())
}

fn home() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
}

fn say(report: &Report) -> io::Result<()> {
    let mut line = serde_json::to_vec(report)?;
    line.push(b'\n');
    let mut out = io::stdout().lock();
    out.write_all(&line)?;
    out.flush()
}
