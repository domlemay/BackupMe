//! Fenêtre de BackupMe. Elle ne fait aucun travail : elle interroge le service.

// Pas de console à côté de la fenêtre sous Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use backupme_core::{
    client,
    protocol::{Command, Response},
};

#[tauri::command]
async fn call_service(command: Command) -> Result<Response, String> {
    tauri::async_runtime::spawn_blocking(move || client::call(command))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![call_service])
        .run(tauri::generate_context!())
        .expect("la fenêtre n'a pas pu démarrer");
}
