//! Ce qui mérite d'avertir l'utilisateur.

use crate::{
    backups::{Backup, Error, Outcome, Suspect},
    schedule::Schedule,
    settings::Preferences,
};
use jiff::Timestamp;
use serde::Serialize;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Alert {
    /// La dernière sauvegarde a échoué.
    Failed {
        error: Option<Error>,
    },
    /// Ce qui devait repartir après la sauvegarde n'est pas reparti.
    AfterFailed {
        error: Error,
    },
    /// Rien n'a réussi depuis plusieurs jours, malgré l'horaire.
    Late {
        days: i64,
    },
    /// Une copie ailleurs n'est pas à jour.
    CopyFailed {
        folder: PathBuf,
        error: Error,
    },
    /// Une grande partie des fichiers a changé ou disparu d'un coup.
    Suspect(Suspect),
    /// Le contrôle du coffre a trouvé des données abîmées.
    Damaged,
    LowSpace {
        free: u64,
        total: u64,
    },
}

/// Espace du disque de destination.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Space {
    pub free: u64,
    pub total: u64,
    /// Espace réellement réservé.
    pub reserved: u64,
}

pub fn alerts(b: &Backup, p: &Preferences, space: Option<Space>, now: Timestamp) -> Vec<Alert> {
    let mut found = Vec::new();
    if let Some(s) = &b.suspect {
        found.push(Alert::Suspect(s.clone()));
    }
    if b.damaged || b.unreadable.is_some() {
        found.push(Alert::Damaged);
    }
    if let Some(r) = b.runs.first().filter(|r| r.outcome == Outcome::Failed) {
        found.push(Alert::Failed {
            error: r.error.clone(),
        });
    }
    if let Some(error) = b.runs.first().and_then(|r| r.after.clone()) {
        found.push(Alert::AfterFailed { error });
    }
    for c in &b.copies {
        if let Some(error) = &c.error {
            found.push(Alert::CopyFailed {
                folder: c.folder.clone(),
                error: error.clone(),
            });
        }
    }
    if b.options.schedule != Schedule::Manual && !b.options.paused {
        // Sans réussite connue, on compte depuis le plus ancien essai.
        let since = b.last_success().or(b.runs.last());
        let days = since
            .and_then(|r| r.finished.parse::<Timestamp>().ok())
            .map_or(0, |t| now.duration_since(t).as_hours() / 24);
        let allowed = i64::from(p.late_days.max(1)) + b.options.schedule.period_days() - 1;
        if days >= allowed {
            found.push(Alert::Late { days });
        }
    }
    if let Some(s) = space {
        // La réserve appartient à BackupMe : elle compte comme libre.
        let free = s.free.saturating_add(s.reserved);
        if u128::from(free) * 100 < u128::from(s.total) * u128::from(p.low_space) {
            found.push(Alert::LowSpace {
                free,
                total: s.total,
            });
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{backups::Run, restic::Problems, selection::Selection, settings::Options};

    fn run(outcome: Outcome, day: &str) -> Run {
        let at = format!("{day}T20:00:00Z");
        Run {
            started: at.clone(),
            finished: at,
            outcome,
            files: 1,
            bytes: 1,
            added: 1,
            problems: Problems::default(),
            error: None,
            upkeep: None,
            after: None,
            scheduled: true,
        }
    }

    fn backup(schedule: Schedule, runs: Vec<Run>) -> Backup {
        Backup {
            format: Default::default(),
            server: None,
            room: None,
            id: "a".into(),
            name: "a".into(),
            selection: Selection::default(),
            folder: "/x".into(),
            runs,
            options: Options {
                schedule,
                ..Options::default()
            },
            checked: None,
            check_part: 0,
            damaged: false,
            tried: None,
            unreadable: None,
            known_files: None,
            suspect: None,
            copies: Vec::new(),
            preparations: Vec::new(),
            later: Default::default(),
        }
    }

    #[test]
    fn warns_when_late_but_never_for_manual_or_paused_backups() {
        let now: Timestamp = "2026-12-31T21:00:00Z".parse().unwrap();
        let p = Preferences::default();
        let day = Schedule::Day {
            hour: 20,
            minute: 0,
        };
        let runs = vec![
            run(Outcome::Cancelled, "2026-12-30"),
            run(Outcome::Success, "2026-12-28"),
        ];
        let mut b = backup(day, runs.clone());
        assert_eq!(alerts(&b, &p, None, now), [Alert::Late { days: 3 }]);
        b.options.paused = true;
        assert_eq!(alerts(&b, &p, None, now), []);
        assert_eq!(
            alerts(&backup(Schedule::Manual, runs.clone()), &p, None, now),
            []
        );
        let week = Schedule::Week {
            weekday: 1,
            hour: 20,
            minute: 0,
        };
        assert_eq!(alerts(&backup(week, runs), &p, None, now), []);
    }

    #[test]
    fn warns_about_failures_and_space() {
        let now: Timestamp = "2026-12-31T21:00:00Z".parse().unwrap();
        let b = backup(Schedule::Manual, vec![run(Outcome::Failed, "2026-12-31")]);
        let space = |free, reserved| {
            Some(Space {
                free,
                total: 100,
                reserved,
            })
        };
        let p = Preferences::default();
        assert_eq!(
            alerts(&b, &p, space(9, 0), now),
            [
                Alert::Failed { error: None },
                Alert::LowSpace {
                    free: 9,
                    total: 100
                }
            ]
        );
        assert_eq!(alerts(&b, &p, space(9, 5), now).len(), 1);
    }
}
