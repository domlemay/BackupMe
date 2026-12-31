//! Fenêtre de BackupMe.
//!
//! Les sauvegardes lancées à la main tournent ici, avec les droits de la
//! personne connectée. Le service, qui a plus de droits, ne touche encore à
//! aucun fichier de l'utilisateur.

// Pas de console à côté de la fenêtre sous Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use backupme_core::{
    backups::{Backup, Backups, Destination, Error, NewBackup, Run, Secrets},
    client,
    disks::{self, Disk},
    explorer,
    protocol::{Command, Response},
    restic::{default_binary, Progress, Restic, Snapshot},
    selection::{Selection, Size},
    vault::{self, Item, Place, Restored, Vault},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, MutexGuard, PoisonError,
    },
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WebviewWindow, WindowEvent};
use tauri_plugin_dialog::DialogExt;

type Flag = Arc<AtomicBool>;

struct Desk {
    backups: Backups,
    /// Sauvegarde ou restauration en cours. Une seule à la fois.
    busy: Mutex<Option<Flag>>,
    measures: Mutex<HashMap<String, Flag>>,
    /// Coffre ouvert avec un mot de passe, et la sauvegarde connue s'il y a lieu.
    opened: Mutex<Option<(Option<String>, Vault)>>,
}

/// Trousseau du système : Windows, macOS ou Secret Service sous Linux.
struct Keychain;

fn entry(id: &str) -> Result<keyring::v1::Entry, String> {
    keyring::v1::Entry::new("app.backupme.desktop", id).map_err(|e| e.to_string())
}

impl Secrets for Keychain {
    fn set(&self, id: &str, secret: &str) -> Result<(), String> {
        entry(id)?.set_password(secret).map_err(|e| e.to_string())
    }
    fn get(&self, id: &str) -> Option<String> {
        entry(id).ok()?.get_password().ok()
    }
    fn delete(&self, id: &str) {
        if let Ok(e) = entry(id) {
            let _ = e.delete_credential();
        }
    }
}

fn hold<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn other(e: impl std::fmt::Display) -> Error {
    Error::Other {
        detail: e.to_string(),
    }
}

/// Travail hors du fil de la fenêtre, qui reste fluide.
async fn work<T: Send + 'static>(
    app: AppHandle,
    f: impl FnOnce(&AppHandle, &Desk) -> Result<T, Error> + Send + 'static,
) -> Result<T, Error> {
    tauri::async_runtime::spawn_blocking(move || f(&app, &app.state::<Desk>()))
        .await
        .map_err(other)?
}

impl Desk {
    fn long_job<T>(&self, f: impl FnOnce(&AtomicBool) -> Result<T, Error>) -> Result<T, Error> {
        struct Free<'a>(&'a Desk);
        impl Drop for Free<'_> {
            fn drop(&mut self) {
                *hold(&self.0.busy) = None;
            }
        }
        let flag = Flag::default();
        {
            let mut busy = hold(&self.busy);
            if busy.is_some() {
                return Err(other("un autre travail est en cours"));
            }
            *busy = Some(flag.clone());
        }
        let _free = Free(self);
        f(&flag)
    }

    fn cancel(&self) {
        if let Some(f) = hold(&self.busy).as_ref() {
            f.store(true, Ordering::Relaxed);
        }
    }

    /// Arrête restic avant de quitter, pour ne pas le laisser seul.
    fn stop(&self) {
        self.cancel();
        let start = Instant::now();
        while hold(&self.busy).is_some() && start.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    fn vault(&self, source: &Source) -> Result<Vault, Error> {
        let wanted = match source {
            Source::Known(id) => Some(id.clone()),
            Source::Opened => None,
        };
        if let Some((id, v)) = hold(&self.opened).as_ref() {
            if *id == wanted {
                return Ok(v.clone());
            }
        }
        self.backups.known_vault(&wanted.ok_or(Error::NotFound)?)
    }
}

/// Coffre à parcourir : une sauvegarde de la liste, ou un dossier ouvert.
#[derive(Deserialize)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
enum Source {
    Known(String),
    Opened,
}

#[tauri::command]
async fn call_service(command: Command) -> Result<Response, String> {
    tauri::async_runtime::spawn_blocking(move || client::call(command))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct Places {
    home: PathBuf,
    disks: Vec<Disk>,
}

#[tauri::command]
async fn places(app: AppHandle) -> Result<Places, Error> {
    work(app, |app, _| {
        Ok(Places {
            home: app.path().home_dir().map_err(other)?,
            disks: disks::list(),
        })
    })
    .await
}

#[tauri::command]
async fn list_folder(app: AppHandle, path: PathBuf) -> Result<Vec<explorer::Entry>, Error> {
    work(app, move |_, _| explorer::list(&path).map_err(other)).await
}

/// Une nouvelle mesure du même nom remplace la précédente, qui rend `null`.
#[tauri::command]
async fn measure(
    app: AppHandle,
    token: String,
    selection: Selection,
) -> Result<Option<Size>, Error> {
    work(app, move |_, desk| {
        let flag = Flag::default();
        if let Some(old) = hold(&desk.measures).insert(token.clone(), flag.clone()) {
            old.store(true, Ordering::Relaxed);
        }
        let size = desk.backups.measure(&selection, &flag);
        let mut running = hold(&desk.measures);
        if running.get(&token).is_some_and(|f| Arc::ptr_eq(f, &flag)) {
            running.remove(&token);
        }
        Ok(size)
    })
    .await
}

#[tauri::command]
fn stop_measures(desk: State<'_, Desk>) {
    for (_, flag) in hold(&desk.measures).drain() {
        flag.store(true, Ordering::Relaxed);
    }
}

#[tauri::command]
async fn pick_folder(app: AppHandle) -> Result<Option<PathBuf>, Error> {
    work(app, |app, _| {
        app.dialog()
            .file()
            .blocking_pick_folder()
            .map(|p| p.into_path().map_err(other))
            .transpose()
    })
    .await
}

#[tauri::command]
async fn destination(app: AppHandle, new: NewBackup) -> Result<Destination, Error> {
    work(app, move |_, desk| desk.backups.destination(&new)).await
}

#[tauri::command]
fn new_recovery_key() -> Result<String, Error> {
    vault::new_recovery_key().map_err(other)
}

/// Demande où enregistrer la clé. Rend faux si la personne annule.
#[tauri::command]
async fn save_recovery_key(app: AppHandle, name: String, text: String) -> Result<bool, Error> {
    work(app, move |app, _| {
        let Some(path) = app
            .dialog()
            .file()
            .set_file_name(name)
            .add_filter("Texte", &["txt"])
            .blocking_save_file()
        else {
            return Ok(false);
        };
        std::fs::write(path.into_path().map_err(other)?, text).map_err(other)?;
        Ok(true)
    })
    .await
}

#[tauri::command]
fn print_page(window: WebviewWindow) -> Result<(), Error> {
    window.print().map_err(other)
}

#[tauri::command]
async fn list_backups(app: AppHandle) -> Result<Vec<Backup>, Error> {
    work(app, |_, desk| desk.backups.list()).await
}

#[tauri::command]
async fn create_backup(
    app: AppHandle,
    new: NewBackup,
    password: String,
    recovery_key: String,
) -> Result<Backup, Error> {
    work(app, move |_, desk| {
        desk.backups.create(new, &password, &recovery_key)
    })
    .await
}

#[tauri::command]
async fn update_selection(app: AppHandle, id: String, selection: Selection) -> Result<(), Error> {
    work(app, move |_, desk| {
        desk.backups.update_selection(&id, selection)
    })
    .await
}

#[tauri::command]
async fn forget_backup(app: AppHandle, id: String, password: String) -> Result<(), Error> {
    work(app, move |_, desk| desk.backups.forget(&id, &password)).await
}

#[tauri::command]
async fn run_backup(app: AppHandle, id: String, password: Option<String>) -> Result<Run, Error> {
    work(app, move |app, desk| {
        desk.long_job(|flag| {
            desk.backups
                .run(&id, password.as_deref(), flag, &mut |p| show(app, p))
        })
    })
    .await
}

fn show(app: &AppHandle, p: Progress) {
    let _ = app.emit("progress", p);
}

#[tauri::command]
fn cancel_job(desk: State<'_, Desk>) {
    desk.cancel();
}

/// Ouvre un coffre avec un mot de passe : une sauvegarde de la liste, ou un
/// dossier venu d'un autre ordinateur.
#[tauri::command]
async fn open_vault(
    app: AppHandle,
    id: Option<String>,
    folder: Option<PathBuf>,
    password: String,
) -> Result<(), Error> {
    work(app, move |_, desk| {
        let vault = match (&id, folder) {
            (Some(id), _) => desk.backups.unlock(id, &password)?,
            (None, Some(f)) => desk.backups.open_folder(&f, &password)?,
            (None, None) => return Err(Error::NotFound),
        };
        *hold(&desk.opened) = Some((id, vault));
        Ok(())
    })
    .await
}

#[tauri::command]
fn close_vault(desk: State<'_, Desk>) {
    *hold(&desk.opened) = None;
}

#[tauri::command]
async fn versions(app: AppHandle, source: Source) -> Result<Vec<Snapshot>, Error> {
    work(app, move |_, desk| Ok(desk.vault(&source)?.versions()?)).await
}

#[tauri::command]
async fn browse(
    app: AppHandle,
    source: Source,
    version: Snapshot,
    folder: String,
) -> Result<Vec<Item>, Error> {
    work(app, move |_, desk| {
        Ok(desk.vault(&source)?.browse(&version, &folder)?)
    })
    .await
}

#[derive(Deserialize)]
struct Restoration {
    source: Source,
    version: Snapshot,
    /// Vide pour toute la version.
    items: Vec<String>,
    place: Place,
    label: String,
    /// Exigé pour une sauvegarde de la liste.
    password: String,
}

#[tauri::command]
async fn restore(app: AppHandle, request: Restoration) -> Result<Restored, Error> {
    work(app, move |app, desk| {
        let r = request;
        let vault = match &r.source {
            Source::Known(id) => desk.backups.unlock(id, &r.password)?,
            Source::Opened => desk.vault(&r.source)?,
        };
        desk.long_job(|flag| {
            Ok(
                vault.restore(&r.version, &r.items, &r.place, &r.label, flag, &mut |p| {
                    show(app, p)
                })?,
            )
        })
    })
    .await
}

#[tauri::command]
async fn quit(app: AppHandle) {
    let _ = work(app.clone(), |_, desk| {
        desk.stop();
        Ok(())
    })
    .await;
    app.exit(0);
}

fn main() {
    tauri::Builder::default()
        // Deux fenêtres écriraient dans le même fichier de réglages.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            app.manage(Desk {
                backups: Backups::new(
                    app.path().app_local_data_dir()?,
                    app.path().home_dir().ok(),
                    Restic::new(default_binary()),
                    Box::new(Keychain),
                ),
                busy: Mutex::default(),
                measures: Mutex::default(),
                opened: Mutex::default(),
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if hold(&window.state::<Desk>().busy).is_some() {
                    api.prevent_close();
                    let _ = window.emit("close-asked", ());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            call_service,
            places,
            list_folder,
            measure,
            stop_measures,
            pick_folder,
            destination,
            new_recovery_key,
            save_recovery_key,
            print_page,
            list_backups,
            create_backup,
            update_selection,
            forget_backup,
            run_backup,
            cancel_job,
            open_vault,
            close_vault,
            versions,
            browse,
            restore,
            quit
        ])
        .build(tauri::generate_context!())
        .expect("la fenêtre n'a pas pu démarrer")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                app.state::<Desk>().stop();
            }
        });
}
