//! Ce qui reste quand la fenêtre est fermée : l'icône près de l'horloge et les
//! avertissements. La fenêtre est détruite, et non cachée, pour libérer sa mémoire.

use crate::{
    hold, open_window,
    service::{overview, Overview},
    Desk,
};
use backupme_core::{
    alerts::Alert,
    backups::{Error, Outcome},
    protocol::TaskState,
};
use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};
use tauri::{
    image::Image,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{TrayIcon, TrayIconBuilder},
    AppHandle, Manager,
};
use tauri_plugin_notification::NotificationExt;

const TICK: Duration = Duration::from_secs(60);
/// Une alerte qui dure est rappelée chaque jour.
const REMIND: Duration = Duration::from_secs(24 * 3600);

/// Textes montrés hors de la fenêtre. Le reste est dans app/src/i18n.ts.
struct Texts {
    open: &'static str,
    restore: &'static str,
    settings: &'static str,
    pause: &'static str,
    resume: &'static str,
    quit: &'static str,
    none: &'static str,
    paused: &'static str,
    running: &'static str,
    good: fn(usize, usize) -> String,
    failed: fn(&str) -> String,
    vault_missing: &'static str,
    failed_help: &'static str,
    late: fn(&str, i64) -> String,
    late_help: &'static str,
    copy: fn(&str) -> String,
    copy_help: &'static str,
    after: fn(&str) -> String,
    after_help: &'static str,
    suspect: fn(&str) -> String,
    suspect_help: &'static str,
    damaged: fn(&str) -> String,
    damaged_help: &'static str,
    low: fn(&str) -> String,
    low_help: &'static str,
    success: fn(&str) -> String,
    incomplete: fn(&str) -> String,
}

const FR: Texts = Texts {
    open: "Ouvrir BackupMe",
    restore: "Restaurer des fichiers",
    settings: "Réglages",
    pause: "Mettre en pause pendant 1 heure",
    resume: "Reprendre maintenant",
    quit: "Quitter",
    none: "Aucune sauvegarde",
    paused: "En pause",
    running: "Sauvegarde en cours",
    good: |n, of| format!("Sauvegardes sans problème : {n} sur {of}"),
    failed: |n| format!("« {n} » a échoué"),
    vault_missing: "Le disque de sauvegarde est introuvable. Il est peut-être débranché.",
    failed_help: "Vos versions précédentes sont intactes. Ouvrez BackupMe pour voir la raison.",
    late: |n, d| {
        format!(
            "« {n} » : rien de réussi depuis {d} jour{}",
            if d > 1 { "s" } else { "" }
        )
    },
    late_help: "Aucune sauvegarde n’a réussi depuis. Ouvrez BackupMe pour voir pourquoi.",
    copy: |n| format!("Une copie de « {n} » n’est pas à jour"),
    copy_help:
        "La sauvegarde principale n’est pas touchée. Rebranchez le disque de la copie ou le NAS.",
    after: |n| format!("Après « {n} », la remise en marche a échoué"),
    after_help: "Les fichiers sont sauvegardés, mais une machine virtuelle ou un programme est peut-être resté arrêté.",
    suspect: |n| format!("« {n} » : beaucoup de fichiers ont changé d’un coup"),
    suspect_help: "Les anciennes versions sont gardées. Ouvrez BackupMe pour dire si c’est normal.",
    damaged: |n| format!("Le coffre de « {n} » est abîmé"),
    damaged_help: "Des données du coffre sont illisibles. Ouvrez BackupMe pour voir quoi faire.",
    low: |n| format!("Il reste peu d’espace pour « {n} »"),
    low_help: "Libérez de l’espace sur le disque de sauvegarde avant qu’il soit plein.",
    success: |n| format!("« {n} » est à jour"),
    incomplete: |n| format!("« {n} » est faite, mais des fichiers manquent"),
};

const EN: Texts = Texts {
    open: "Open BackupMe",
    restore: "Restore files",
    settings: "Settings",
    pause: "Pause for 1 hour",
    resume: "Resume now",
    quit: "Quit",
    none: "No backups",
    paused: "Paused",
    running: "Backup running",
    good: |n, of| format!("Backups without a problem: {n} of {of}"),
    failed: |n| format!("“{n}” failed"),
    vault_missing: "The backup disk cannot be found. It may be unplugged.",
    failed_help: "Your earlier versions are intact. Open BackupMe to see the reason.",
    late: |n, d| {
        format!(
            "“{n}”: no success for {d} day{}",
            if d > 1 { "s" } else { "" }
        )
    },
    late_help: "No backup has succeeded since. Open BackupMe to see why.",
    copy: |n| format!("A copy of “{n}” is out of date"),
    copy_help: "The main backup is not affected. Plug the drive of the copy or the NAS back in.",
    after: |n| format!("After “{n}”, starting things again failed"),
    after_help: "The files are backed up, but a virtual machine or a program may still be stopped.",
    suspect: |n| format!("“{n}”: many files changed at once"),
    suspect_help: "Old versions are being kept. Open BackupMe to say whether this is normal.",
    damaged: |n| format!("The vault of “{n}” is damaged"),
    damaged_help: "Some data in the vault cannot be read. Open BackupMe to see what to do.",
    low: |n| format!("Little space left for “{n}”"),
    low_help: "Free up space on the backup disk before it is full.",
    success: |n| format!("“{n}” is up to date"),
    incomplete: |n| format!("“{n}” is done, but some files are missing"),
};

fn texts() -> &'static Texts {
    let french = sys_locale::get_locale().is_some_and(|l| l.to_lowercase().starts_with("fr"));
    if french {
        &FR
    } else {
        &EN
    }
}

struct Tray {
    icon: TrayIcon,
    state: MenuItem<tauri::Wry>,
    pause: MenuItem<tauri::Wry>,
}

#[derive(Default)]
pub struct Memory {
    tray: Mutex<Option<Tray>>,
    /// Dernier avertissement donné, par sauvegarde et par sorte.
    told: Mutex<HashMap<(String, &'static str), Instant>>,
    /// Dernière exécution vue, pour confirmer les réussites.
    seen: Mutex<Option<HashMap<String, String>>>,
}

pub fn start(app: &AppHandle) -> tauri::Result<()> {
    let t = texts();
    let item = |id: &str, text: &str, on: bool| MenuItem::with_id(app, id, text, on, None::<&str>);
    let state = item("state", t.none, false)?;
    let pause = item("pause", t.pause, true)?;
    let line = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(
        app,
        &[
            &state,
            &line,
            &item("home", t.open, true)?,
            &item("recover", t.restore, true)?,
            &item("settings", t.settings, true)?,
            &line,
            &pause,
            &item("quit", t.quit, true)?,
        ],
    )?;
    let icon = TrayIconBuilder::with_id("backupme")
        .icon(picture(app, false))
        .tooltip("BackupMe")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "quit" => {
                let app = app.clone();
                std::thread::spawn(move || {
                    app.state::<Desk>().stop();
                    app.exit(0);
                });
            }
            "pause" => {
                let app = app.clone();
                std::thread::spawn(move || {
                    let _ = toggle_pause(&app.state::<Desk>());
                    refresh(&app);
                });
            }
            view => open_window(app, view),
        })
        .build(app);
    // Certains bureaux Linux n'ont pas de place pour cette icône.
    match icon {
        Ok(icon) => *hold(&app.state::<Memory>().tray) = Some(Tray { icon, state, pause }),
        Err(e) => eprintln!("Icône près de l'horloge : {e}"),
    }
    let app = app.clone();
    std::thread::spawn(move || loop {
        refresh(&app);
        std::thread::sleep(TICK);
    });
    Ok(())
}

pub fn toggle_pause(desk: &Desk) -> Result<(), Error> {
    let mut p = desk.backups.preferences()?;
    let now = jiff::Timestamp::now();
    p.paused_until = match p.paused_until {
        Some(t) if t > now => None,
        _ => now.checked_add(jiff::ToSpan::hours(1)).ok(),
    };
    desk.backups.set_preferences(p)
}

/// Icône de l'application, avec un point orange s'il y a un problème.
fn picture(app: &AppHandle, problem: bool) -> Image<'static> {
    let Some(base) = app.default_window_icon() else {
        return Image::new_owned(vec![0; 4], 1, 1);
    };
    let (w, h) = (base.width(), base.height());
    let mut rgba = base.rgba().to_vec();
    if problem {
        let r = f64::from(w) * 0.24;
        let (cx, cy) = (f64::from(w) - r, f64::from(h) - r);
        for (i, px) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let (x, y) = ((i as u32 % w) as f64, (i as u32 / w) as f64);
            let d = (x + 0.5 - cx).hypot(y + 0.5 - cy);
            if d < r * 0.8 {
                px.copy_from_slice(&[0xf2, 0x7a, 0x1f, 0xff]);
            } else if d < r {
                px.copy_from_slice(&[0xff; 4]);
            }
        }
    }
    Image::new_owned(rgba, w, h)
}

/// Met l'icône à jour et avertit au besoin.
pub fn refresh(app: &AppHandle) {
    let Ok(o) = overview(&app.state::<Desk>().backups, None) else {
        return;
    };
    show_state(app, &o);
    for (title, body) in news(&app.state::<Memory>(), &o, texts(), Instant::now()) {
        if let Err(e) = app.notification().builder().title(title).body(body).show() {
            eprintln!("Avertissement non affiché : {e}");
        }
    }
}

fn show_state(app: &AppHandle, o: &Overview) {
    let t = texts();
    let good = o.backups.iter().filter(|b| b.alerts.is_empty()).count();
    let paused = o
        .preferences
        .paused_until
        .is_some_and(|p| p > jiff::Timestamp::now());
    let running = o
        .backups
        .iter()
        .any(|b| matches!(b.state, Some(TaskState::Running { .. })));
    let text = if o.backups.is_empty() {
        t.none.to_owned()
    } else if running {
        t.running.to_owned()
    } else if paused {
        t.paused.to_owned()
    } else {
        (t.good)(good, o.backups.len())
    };
    let memory = app.state::<Memory>();
    let tray = hold(&memory.tray);
    let Some(tray) = tray.as_ref() else { return };
    let _ = tray.state.set_text(&text);
    let _ = tray.pause.set_text(if paused { t.resume } else { t.pause });
    let _ = tray.icon.set_tooltip(Some(format!("BackupMe\n{text}")));
    let _ = tray
        .icon
        .set_icon(Some(picture(app, good < o.backups.len())));
}

/// Avertissements à montrer maintenant.
fn news(memory: &Memory, o: &Overview, t: &Texts, now: Instant) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut told = hold(&memory.told);
    let mut current = Vec::new();
    for b in &o.backups {
        let name = &b.backup.name;
        for a in &b.alerts {
            let (kind, title, body) = match a {
                Alert::Failed { error } => {
                    let help = if matches!(error, Some(Error::VaultMissing)) {
                        t.vault_missing
                    } else {
                        t.failed_help
                    };
                    ("failed", (t.failed)(name), help)
                }
                Alert::Late { days } => ("late", (t.late)(name, *days), t.late_help),
                Alert::CopyFailed { .. } => ("copy", (t.copy)(name), t.copy_help),
                Alert::AfterFailed { .. } => ("after", (t.after)(name), t.after_help),
                Alert::Suspect(_) => ("suspect", (t.suspect)(name), t.suspect_help),
                Alert::Damaged => ("damaged", (t.damaged)(name), t.damaged_help),
                Alert::LowSpace { .. } => ("low", (t.low)(name), t.low_help),
            };
            let key = (b.backup.id.clone(), kind);
            current.push(key.clone());
            let due = told
                .get(&key)
                .is_none_or(|at| now.duration_since(*at) >= REMIND);
            if due {
                told.insert(key, now);
                out.push((title, body.to_owned()));
            }
        }
    }
    // Un problème réglé, puis revenu, est annoncé de nouveau.
    told.retain(|k, _| current.contains(k));

    let latest: HashMap<String, String> = o
        .backups
        .iter()
        .filter_map(|b| Some((b.backup.id.clone(), b.backup.runs.first()?.started.clone())))
        .collect();
    let mut seen = hold(&memory.seen);
    // Au premier passage, les anciennes réussites ne sont pas des nouvelles.
    if let Some(seen) = seen.as_ref().filter(|_| o.preferences.notify_success) {
        for b in &o.backups {
            let Some(r) = b.backup.runs.first() else {
                continue;
            };
            if seen.get(&b.backup.id) == Some(&r.started) {
                continue;
            }
            match r.outcome {
                Outcome::Success => out.push(((t.success)(&b.backup.name), String::new())),
                Outcome::Incomplete => out.push(((t.incomplete)(&b.backup.name), String::new())),
                _ => {}
            }
        }
    }
    *seen = Some(latest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::service::{Link, Row};
    use backupme_core::{backups::Backup, settings::Preferences};

    fn view(alerts: Vec<Alert>, started: &str) -> Overview {
        let backup: Backup = serde_json::from_value(serde_json::json!({
            "id": "a", "name": "Photos", "folder": "/x",
            "selection": { "rules": {}, "skip_temporary": true, "skip_names": [] },
            "runs": [{ "started": started, "finished": started, "outcome": "success",
                "files": 1, "bytes": 1, "added": 1, "problems": { "count": 0, "first": [] } }],
        }))
        .unwrap();
        Overview {
            backups: vec![Row {
                backup,
                alerts,
                space: None,
                managed: true,
                next: None,
                state: None,
            }],
            service: Link::Ready,
            open_files: false,
            preferences: Preferences {
                notify_success: true,
                ..Preferences::default()
            },
            os: "linux",
        }
    }

    #[test]
    fn says_each_thing_once_then_reminds_the_next_day() {
        let m = Memory::default();
        let now = Instant::now();
        let day = |n: u32| now + REMIND * n;
        let count = |o: &Overview, at| news(&m, o, &FR, at).len();
        let late = view(vec![Alert::Late { days: 3 }], "1");
        assert_eq!(count(&late, now), 1);
        assert_eq!(count(&late, now + TICK), 0);
        assert_eq!(count(&late, day(1)), 1);
        // Réglé, puis de retour.
        assert_eq!(count(&view(vec![], "1"), day(1)), 0);
        assert_eq!(count(&late, day(1)), 1);
        // Une nouvelle réussite est confirmée une fois.
        assert_eq!(count(&view(vec![], "2"), day(1)), 1);
        assert_eq!(count(&view(vec![], "2"), day(1)), 0);
    }
}
