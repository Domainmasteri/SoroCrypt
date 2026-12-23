#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::{Deserialize, Serialize};
use sorocrypt_core as vault;
use std::path::Path;
use tauri_plugin_dialog::DialogExt;
use zeroize::Zeroizing;

#[derive(Deserialize)]
struct Request {
    op: String,
    path: String,
    other: String,
    password: String,
    next: String,
    chunked: bool,
}

#[derive(Serialize)]
struct Item {
    path: String,
    size: u64,
    directory: bool,
}

#[tauri::command]
async fn execute(request: Request) -> Result<Vec<Item>, ()> {
    tauri::async_runtime::spawn_blocking(move || {
        let pw = Zeroizing::new(request.password);
        let new = Zeroizing::new(request.next);
        let path = Path::new(&request.path);
        let other = Path::new(&request.other);
        match request.op.as_str() {
            "create" => vault::create(path, &new, request.chunked),
            "verify" => vault::verify(path, &pw),
            "import" => vault::import(path, &pw, other),
            "export" => vault::export(path, &pw, other),
            "convert" => vault::convert(path, &pw, other, request.chunked),
            "change-password" => vault::change_password(path, &pw, &new),
            "list" => {
                let entries = vault::list(path, &pw).map_err(|_| ())?;
                return Ok(entries.into_iter().map(|e| Item {
                    path: e.path, size: e.size, directory: e.directory,
                }).collect());
            }
            _ => return Err(()),
        }.map_err(|_| ())?;
        Ok(Vec::new())
    }).await.map_err(|_| ())?
}

#[tauri::command]
async fn choose(app: tauri::AppHandle, kind: String) -> Option<String> {
    let dialog = app.dialog().file();
    let result = match kind.as_str() {
        "folder" => dialog.blocking_pick_folder(),
        "file" => dialog.blocking_pick_file(),
        "save" => dialog.blocking_save_file(),
        _ => None,
    }?;
    result.into_path().ok()?.to_str().map(str::to_owned)
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![execute, choose])
        .run(tauri::generate_context!())
        .expect("SoroCrypt");
}
