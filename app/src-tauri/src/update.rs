//! Mises à jour : une nouvelle version vient de GitHub et n'est installée que si
//! sa signature répond à la clé publique de `tauri.conf.json`.

use crate::{hold, other, service, work, Desk};
use backupme_core::backups::Error;
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tauri_plugin_updater::UpdaterExt;

#[derive(Serialize)]
pub struct Found {
    current: String,
    /// Sans clé publique, comme dans une copie fabriquée à la main, rien ne
    /// peut être vérifié : rien n'est cherché.
    possible: bool,
    version: Option<String>,
    notes: Option<String>,
}

fn possible(app: &AppHandle) -> bool {
    let key = app.config().plugins.0.get("updater");
    key.and_then(|u| u["pubkey"].as_str())
        .is_some_and(|k| !k.is_empty())
}

#[tauri::command]
pub async fn check_update(app: AppHandle) -> Result<Found, Error> {
    let mut found = Found {
        current: app.package_info().version.to_string(),
        possible: possible(&app),
        version: None,
        notes: None,
    };
    if found.possible {
        let updater = app.updater().map_err(other)?;
        if let Some(u) = updater.check().await.map_err(other)? {
            found.version = Some(u.version);
            found.notes = u.body;
        }
    }
    Ok(found)
}

/// Télécharge, vérifie, installe, puis rouvre l'application.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), Error> {
    if !possible(&app) {
        return Err(Error::NotFound);
    }
    let updater = app.updater().map_err(other)?;
    let update = updater.check().await.map_err(other)?;
    let update = update.ok_or(Error::NotFound)?;
    let (mut done, mut told) = (0u64, 0);
    let window = app.clone();
    let bytes = update
        .download(
            move |n, total| {
                done += n as u64;
                let share = total.map_or(0, |t| done * 100 / t.max(1));
                if share != told {
                    told = share;
                    let _ = window.emit("update-progress", share);
                }
            },
            || {},
        )
        .await
        .map_err(other)?;
    // L'installation arrête le service : jamais pendant une sauvegarde.
    work(app, move |app, desk| {
        idle(desk)?;
        update.install(bytes).map_err(other)?;
        app.restart()
    })
    .await
}

fn idle(desk: &Desk) -> Result<(), Error> {
    if hold(&desk.busy).is_some() || service::is_working() {
        return Err(Error::Busy);
    }
    Ok(())
}
