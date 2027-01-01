//! Fenêtre de BackupMe.
//!
//! Les sauvegardes sont confiées au service, qui les fait avec les droits de la
//! personne connectée, même fenêtre fermée. Sans service, celles lancées à la
//! main tournent ici.

// Pas de console à côté de la fenêtre sous Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod background;
mod service;
mod update;

use backupme_core::{
    backups::{Backup, Backups, Destination, Error, Launch, NewBackup, Run, Secrets},
    client,
    copies::{Copy, When},
    disks::{self, Cloud, Disk},
    explorer,
    journal::{self, Action, Entry},
    preparation::Preparation,
    protocol::{Command, Response},
    restic::{default_binary, Progress, Restic, Snapshot},
    search::Matches,
    selection::{Selection, Size},
    server::{self, Server},
    settings::{Options, Preferences},
    transfer::{Imported, MAX_SIZE},
    vault::{self, Item, Place, Restored, Vault},
};
use serde::{Deserialize, Serialize};
use service::{overview, Overview};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, MutexGuard, PoisonError,
    },
    time::{Duration, Instant},
};
use tauri::{
    AppHandle, Emitter, Manager, RunEvent, State, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

type Flag = Arc<AtomicBool>;

struct Desk {
    backups: Backups,
    /// Sauvegarde ou restauration en cours. Une seule à la fois.
    busy: Mutex<Option<Flag>>,
    measures: Mutex<HashMap<String, Flag>>,
    /// Coffre ouvert avec un mot de passe, et la sauvegarde connue s'il y a lieu.
    opened: Mutex<Option<(Option<String>, Vault)>>,
    /// Recherche en cours : la suivante la remplace.
    searching: Mutex<Option<Flag>>,
    /// Écran demandé par l'icône près de l'horloge.
    view: Mutex<Option<String>>,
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

    /// Arrête la recherche en cours et la remplace par `next`.
    fn search(&self, next: Option<Flag>) {
        let before = std::mem::replace(&mut *hold(&self.searching), next);
        if let Some(f) = before {
            f.store(true, Ordering::Relaxed);
        }
    }

    /// Arrête restic avant de quitter, pour ne pas le laisser seul.
    fn stop(&self) {
        self.cancel();
        self.search(None);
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
    clouds: Vec<Cloud>,
}

#[tauri::command]
async fn places(app: AppHandle) -> Result<Places, Error> {
    work(app, |app, _| {
        let home = app.path().home_dir().map_err(other)?;
        let disks = disks::list();
        Ok(Places {
            clouds: disks::clouds(&home, &disks),
            home,
            disks,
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

/// Choisit un fichier, limité à une sorte si `extension` est donnée.
#[tauri::command]
async fn pick_file(app: AppHandle, extension: Option<String>) -> Result<Option<PathBuf>, Error> {
    work(app, move |app, _| {
        let mut dialog = app.dialog().file();
        if let Some(e) = &extension {
            dialog = dialog.add_filter(format!(".{e}"), &[e.as_str()]);
        }
        dialog
            .blocking_pick_file()
            .map(|p| p.into_path().map_err(other))
            .transpose()
    })
    .await
}

#[tauri::command]
async fn destination(
    app: AppHandle,
    new: NewBackup,
    server_password: String,
) -> Result<Destination, Error> {
    work(app, move |_, desk| {
        desk.backups.destination(&new, &server_password)
    })
    .await
}

/// Empreinte du serveur, à faire accepter avant d'envoyer un mot de passe.
#[tauri::command]
async fn server_fingerprint(app: AppHandle, host: String, port: u16) -> Result<String, Error> {
    work(app, move |_, _| Ok(server::fingerprint(&host, port)?)).await
}

/// Rétablit l'accès au serveur d'une sauvegarde, ou d'une de ses copies.
#[tauri::command]
async fn reconnect(
    app: AppHandle,
    id: String,
    copy: Option<String>,
    server: Server,
    server_password: String,
) -> Result<(), Error> {
    work(app, move |app, desk| {
        desk.backups
            .reconnect(&id, copy.as_deref(), server, &server_password)?;
        // Le service reçoit la clé, qui peut être nouvelle.
        overview(&desk.backups, Some(&id))?;
        background::refresh(app);
        Ok(())
    })
    .await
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

/// Enregistre les réglages, sans aucun mot de passe. Rend faux si la personne
/// annule.
#[tauri::command]
async fn export_settings(app: AppHandle, name: String) -> Result<bool, Error> {
    work(app, move |app, desk| {
        let Some(path) = app
            .dialog()
            .file()
            .set_file_name(name)
            .add_filter("BackupMe", &["json"])
            .blocking_save_file()
        else {
            return Ok(false);
        };
        let path = path.into_path().map_err(other)?;
        std::fs::write(path, desk.backups.export()?).map_err(other)?;
        Ok(true)
    })
    .await
}

#[tauri::command]
async fn import_settings(app: AppHandle) -> Result<Option<Imported>, Error> {
    work(app, move |app, desk| {
        let Some(path) = app
            .dialog()
            .file()
            .add_filter("BackupMe", &["json"])
            .blocking_pick_file()
        else {
            return Ok(None);
        };
        let path = path.into_path().map_err(other)?;
        if service::outdated() {
            return Err(Error::ServiceOutdated);
        }
        if std::fs::metadata(&path).map_err(other)?.len() > MAX_SIZE {
            return Err(Error::InvalidSettings);
        }
        let text = std::fs::read_to_string(path).map_err(|_| Error::InvalidSettings)?;
        let done = desk.backups.import(&text)?;
        background::refresh(app);
        Ok(Some(done))
    })
    .await
}

#[tauri::command]
fn print_page(window: WebviewWindow) -> Result<(), Error> {
    window.print().map_err(other)
}

#[tauri::command]
async fn get_overview(app: AppHandle) -> Result<Overview, Error> {
    work(app, |_, desk| overview(&desk.backups, None)).await
}

/// Actions faites dans l'application et par elle, la plus récente en premier.
#[tauri::command]
async fn get_history(app: AppHandle) -> Result<Vec<Entry>, Error> {
    work(app, |_, desk| desk.backups.history()).await
}

#[tauri::command]
async fn set_options(app: AppHandle, id: String, options: Options) -> Result<(), Error> {
    work(app, move |app, desk| {
        desk.backups.update_options(&id, options)?;
        background::refresh(app);
        Ok(())
    })
    .await
}

#[tauri::command]
async fn accept_changes(app: AppHandle, id: String) -> Result<(), Error> {
    work(app, move |app, desk| {
        desk.backups.accept_changes(&id)?;
        background::refresh(app);
        Ok(())
    })
    .await
}

#[tauri::command]
async fn set_preferences(app: AppHandle, preferences: Preferences) -> Result<(), Error> {
    work(app, move |app, desk| {
        desk.backups.set_preferences(preferences)?;
        follow_session(app, desk);
        background::refresh(app);
        Ok(())
    })
    .await
}

#[tauri::command]
async fn toggle_pause(app: AppHandle) -> Result<(), Error> {
    work(app, |app, desk| {
        background::toggle_pause(desk)?;
        background::refresh(app);
        Ok(())
    })
    .await
}

/// Lance BackupMe à l'ouverture de session, ou non, selon les réglages.
fn follow_session(app: &AppHandle, desk: &Desk) {
    // Un programme de développement ne doit pas s'installer sur l'ordinateur.
    if cfg!(debug_assertions) {
        return;
    }
    let Ok(p) = desk.backups.preferences() else {
        return;
    };
    let auto = app.autolaunch();
    if auto.is_enabled().unwrap_or(false) != p.start_with_session {
        let done = if p.start_with_session {
            auto.enable()
        } else {
            auto.disable()
        };
        if let Err(e) = done {
            eprintln!("Ouverture de session : {e}");
        }
    }
}

/// `install`, `uninstall`, `allow_open_files` ou `deny_open_files`. Le système
/// demande l'accord d'un administrateur.
#[tauri::command]
async fn change_service(app: AppHandle, action: String) -> Result<(), Error> {
    work(app, move |app, desk| {
        let action = match action.as_str() {
            "install" => Action::InstallService,
            "uninstall" => Action::RemoveService,
            "allow_open_files" => Action::AllowOpenFiles,
            "deny_open_files" => Action::DenyOpenFiles,
            _ => return Err(Error::NotFound),
        };
        let entry = Entry::new(action, journal::now());
        desk.backups.noted(entry, |_| match action {
            Action::InstallService => {
                service::install()?;
                // Le temps que le service ouvre son canal.
                for _ in 0..20 {
                    if client::call(Command::Status).is_ok() {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(250));
                }
                Ok(())
            }
            Action::RemoveService => service::uninstall(),
            _ => service::allow_open_files(action == Action::AllowOpenFiles),
        })?;
        background::refresh(app);
        Ok(())
    })
    .await
}

/// Ouvre les Réglages de macOS à « Accès complet au disque », et montre le
/// programme à y ajouter.
#[tauri::command]
fn open_disk_access() {
    #[cfg(target_os = "macos")]
    for args in [
        &[
            "-R",
            "/Library/Application Support/BackupMe/bin/backupme-service",
        ][..],
        &["x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles"][..],
    ] {
        let _ = std::process::Command::new("/usr/bin/open")
            .args(args)
            .status();
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum SupportPage {
    Donate,
    /// Page du dépôt : elle peut changer sans nouvelle version de l'application.
    Other,
}

/// Montre une page de soutien dans le navigateur. La fenêtre ne choisit pas l'adresse.
#[tauri::command]
fn open_support(app: AppHandle, page: SupportPage) -> bool {
    let address = match page {
        SupportPage::Donate => "https://github.com/sponsors/domlemay",
        SupportPage::Other => "https://github.com/domlemay/BackupMe/blob/main/docs/soutenir.md",
    };
    app.opener().open_url(address, None::<&str>).is_ok()
}

/// Écran demandé avant que la fenêtre soit prête.
#[tauri::command]
fn asked_view(desk: State<'_, Desk>) -> Option<String> {
    hold(&desk.view).take()
}

fn open_window(app: &AppHandle, view: &str) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        let _ = w.emit("view", view);
        return;
    }
    *hold(&app.state::<Desk>().view) = Some(view.to_owned());
    let Some(config) = app.config().app.windows.first().cloned() else {
        return;
    };
    let app = app.clone();
    // Sous Windows, créer une fenêtre dans un événement bloquerait l'application.
    std::thread::spawn(move || {
        let made = WebviewWindowBuilder::from_config(&app, &config).and_then(|b| b.build());
        if let Err(e) = made {
            eprintln!("Fenêtre : {e}");
        }
    });
}

#[tauri::command]
async fn create_backup(
    app: AppHandle,
    new: NewBackup,
    password: String,
    recovery_key: String,
    server_password: String,
) -> Result<Backup, Error> {
    work(app, move |_, desk| {
        desk.backups
            .create(new, &password, &recovery_key, &server_password)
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
/// Rend `null` si le service s'en charge : la fenêtre peut alors se fermer.
async fn run_backup(
    app: AppHandle,
    id: String,
    password: Option<String>,
) -> Result<Option<Run>, Error> {
    work(app, move |app, desk| {
        if password.is_some() {
            let v = desk
                .backups
                .unlock(&id, password.as_deref().unwrap_or_default())?;
            desk.backups.renew_key(&id, &v)?;
        }
        let now = overview(&desk.backups, password.is_some().then_some(&id))?;
        let managed = now.backups.iter().any(|b| b.backup.id == id && b.managed);
        if managed {
            service::ask(Command::Run { id })?;
            return Ok(None);
        }
        let launch = Launch {
            password: password.as_deref(),
            ..Launch::default()
        };
        desk.long_job(|flag| {
            desk.backups
                .run(&id, launch, flag, &mut |p| show(app, p))
                .map(Some)
        })
    })
    .await
}

/// Ajoute un endroit où copier la sauvegarde. La première copie se fait à la
/// prochaine sauvegarde.
#[tauri::command]
async fn add_copy(
    app: AppHandle,
    id: String,
    folder: PathBuf,
    server: Option<Server>,
    server_password: String,
    when: When,
) -> Result<Copy, Error> {
    work(app, move |_, desk| {
        let remote = server.is_some();
        let copy = desk
            .backups
            .add_copy(&id, &folder, server, &server_password, when)?;
        // Des copies lisibles n'avaient peut-être aucune clé avant ce serveur.
        if remote {
            overview(&desk.backups, Some(&id))?;
        }
        Ok(copy)
    })
    .await
}

#[tauri::command]
async fn remove_copy(app: AppHandle, id: String, copy: String) -> Result<(), Error> {
    work(app, move |app, desk| {
        desk.backups.remove_copy(&id, &copy)?;
        background::refresh(app);
        Ok(())
    })
    .await
}

#[tauri::command]
async fn add_preparation(
    app: AppHandle,
    id: String,
    preparation: Preparation,
) -> Result<(), Error> {
    work(app, move |_, desk| {
        if service::outdated() {
            return Err(Error::ServiceOutdated);
        }
        desk.backups.add_preparation(&id, preparation)
    })
    .await
}

#[tauri::command]
async fn remove_preparation(
    app: AppHandle,
    id: String,
    preparation: Preparation,
) -> Result<(), Error> {
    work(app, move |_, desk| {
        desk.backups.remove_preparation(&id, &preparation)
    })
    .await
}

/// Copie tout de suite une sauvegarde sur un disque branché.
#[tauri::command]
async fn quick_copy(
    app: AppHandle,
    id: String,
    folder: PathBuf,
    verify: bool,
) -> Result<PathBuf, Error> {
    work(app, move |app, desk| {
        let mut last = Instant::now();
        desk.long_job(|flag| {
            desk.backups
                .quick_copy(&id, &folder, verify, flag, &mut |done, total| {
                    if last.elapsed() < Duration::from_millis(200) && done < total {
                        return;
                    }
                    last = Instant::now();
                    show(
                        app,
                        Progress {
                            percent_done: done as f64 / total.max(1) as f64,
                            total_bytes: total,
                            bytes_done: done,
                            ..Progress::default()
                        },
                    );
                })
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

/// Arrête une sauvegarde que fait le service.
#[tauri::command]
async fn cancel_task(app: AppHandle, id: String) -> Result<(), Error> {
    work(app, move |_, _| {
        service::ask(Command::Cancel { id }).map(|_| ())
    })
    .await
}

/// Ouvre une sauvegarde de la liste, ou un dossier venu d'un autre ordinateur.
/// Des copies lisibles n'ont pas de mot de passe : il est ignoré.
#[tauri::command]
async fn open_vault(
    app: AppHandle,
    id: Option<String>,
    folder: Option<PathBuf>,
    server: Option<Server>,
    server_password: String,
    password: String,
) -> Result<(), Error> {
    work(app, move |_, desk| {
        let server = server.map(|s| (s, server_password));
        let vault = match (&id, folder) {
            (Some(id), _) => desk.backups.unlock(id, &password)?,
            (None, Some(f)) => desk.backups.open_folder(&f, server, &password)?,
            (None, None) => return Err(Error::NotFound),
        };
        *hold(&desk.opened) = Some((id, vault));
        Ok(())
    })
    .await
}

#[tauri::command]
fn close_vault(desk: State<'_, Desk>) {
    desk.search(None);
    *hold(&desk.opened) = None;
}

#[tauri::command]
async fn versions(app: AppHandle, source: Source) -> Result<Vec<Snapshot>, Error> {
    work(app, move |_, desk| Ok(desk.vault(&source)?.versions()?)).await
}

/// Efface une version pour de bon. Un coffre exige toujours le mot de passe.
#[tauri::command]
async fn delete_version(
    app: AppHandle,
    id: String,
    version: String,
    password: String,
) -> Result<(), Error> {
    work(app, move |_, desk| {
        let vault = desk.backups.unlock(&id, &password)?;
        // Seulement une version qui existe : jamais un texte donné à restic.
        let all = vault.versions()?;
        let v = all
            .iter()
            .find(|v| v.id == version)
            .ok_or(Error::NotFound)?;
        let mut entry =
            Entry::new(Action::DeleteVersion, journal::now()).of(&id, &desk.backups.get(&id)?.name);
        entry.version = Some(v.time.clone());
        desk.long_job(|flag| {
            desk.backups
                .noted(entry, |_| Ok(vault.forget_one(&version, flag)?))
        })
    })
    .await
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

/// Cherche un nom dans toutes les versions.
#[tauri::command]
async fn search(app: AppHandle, source: Source, text: String) -> Result<Matches, Error> {
    let flag = Flag::default();
    app.state::<Desk>().search(Some(flag.clone()));
    work(app, move |_, desk| {
        Ok(desk.vault(&source)?.search(&text, &flag)?)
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
        let mut entry = Entry::new(Action::Restore, journal::now());
        entry.name = Some(vault.name());
        if let Source::Known(id) = &r.source {
            entry = entry.of(id, &desk.backups.get(id)?.name);
        }
        entry.version = Some(r.version.time.clone());
        desk.long_job(|flag| {
            desk.backups.noted(entry, |e| {
                let done =
                    vault.restore(&r.version, &r.items, &r.place, &r.label, flag, &mut |p| {
                        show(app, p)
                    })?;
                e.missing = done.problems.count;
                e.place = done.paths.first().cloned();
                Ok(done)
            })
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

/// Démarrage avec la session : l'icône seulement, sans fenêtre.
const HIDDEN: &str = "--hidden";

fn main() {
    // Lancé par restic pour joindre un serveur : ni fenêtre, ni réglages.
    if std::env::args().nth(1).as_deref() == Some(server::BRIDGE_ARG) {
        std::process::exit(server::bridge());
    }
    tauri::Builder::default()
        // Deux fenêtres écriraient dans le même fichier de réglages.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            open_window(app, "");
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![HIDDEN]),
        ))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_opener::Builder::new()
                .open_js_links_on_click(false)
                .build(),
        )
        .plugin(tauri_plugin_updater::Builder::new().build())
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
                searching: Mutex::default(),
                view: Mutex::default(),
            });
            app.manage(background::Memory::default());
            let app = app.handle();
            background::start(app)?;
            follow_session(app, &app.state::<Desk>());
            if !std::env::args().any(|a| a == HIDDEN) {
                open_window(app, "");
            }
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
            pick_file,
            destination,
            server_fingerprint,
            reconnect,
            new_recovery_key,
            save_recovery_key,
            print_page,
            export_settings,
            import_settings,
            update::check_update,
            update::install_update,
            get_overview,
            get_history,
            set_options,
            accept_changes,
            set_preferences,
            toggle_pause,
            change_service,
            open_disk_access,
            open_support,
            asked_view,
            cancel_task,
            create_backup,
            update_selection,
            forget_backup,
            run_backup,
            cancel_job,
            add_copy,
            remove_copy,
            add_preparation,
            remove_preparation,
            quick_copy,
            open_vault,
            close_vault,
            versions,
            delete_version,
            browse,
            search,
            restore,
            quit
        ])
        .build(tauri::generate_context!())
        .expect("la fenêtre n'a pas pu démarrer")
        .run(|app, event| {
            match event {
                RunEvent::Exit => app.state::<Desk>().stop(),
                // Dernière fenêtre fermée : l'icône près de l'horloge reste.
                RunEvent::ExitRequested {
                    code: None, api, ..
                } => {
                    let p = app.state::<Desk>().backups.preferences();
                    if p.is_ok_and(|p| p.stay_active) {
                        api.prevent_exit();
                    }
                }
                #[cfg(target_os = "macos")]
                RunEvent::Reopen { .. } => open_window(app, ""),
                _ => {}
            }
        });
}
