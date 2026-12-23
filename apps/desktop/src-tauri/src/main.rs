#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use sorocrypt_core::{Engine, Request};
use std::sync::Arc;
use tauri::Manager;
use tauri_plugin_dialog::DialogExt;

#[tauri::command]
async fn execute(
    engine: tauri::State<'_, Arc<Engine>>,
    request: Request,
) -> Result<serde_json::Value, ()> {
    let core = engine.inner().clone();
    tauri::async_runtime::spawn_blocking(move || core.execute(request, None))
        .await
        .map_err(|_| ())
}

#[tauri::command]
async fn choose(app: tauri::AppHandle, kind: String) -> Vec<String> {
    let dialog = app.dialog().file();
    let files = match kind.as_str() {
        "folder" => dialog.blocking_pick_folder().map(|p| vec![p]),
        "file" => dialog.blocking_pick_file().map(|p| vec![p]),
        "files" => dialog.blocking_pick_files(),
        "save" => dialog.blocking_save_file().map(|p| vec![p]),
        _ => None,
    };
    files
        .unwrap_or_default()
        .into_iter()
        .filter_map(|p| p.into_path().ok()?.to_str().map(str::to_owned))
        .collect()
}

fn main() {
    tauri::Builder::default()
        .manage(Engine::shared())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![execute, choose])
        .on_window_event(|window, event| {
            if matches!(
                event,
                tauri::WindowEvent::Destroyed | tauri::WindowEvent::CloseRequested { .. }
            ) {
                window.state::<Arc<Engine>>().lock();
            }
        })
        .run(tauri::generate_context!())
        .expect("SoroCrypt");
}
