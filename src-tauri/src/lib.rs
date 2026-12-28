mod crypto;
mod importer;
mod models;
mod probe;
mod rdp;
mod state;
mod store;
mod wincred;

use importer::ImportPreview;
use models::{MachineInput, MachineUpdate, MachineView, MAX_IMPORT_BYTES};
use state::AppState;
use std::path::PathBuf;
use std::sync::MutexGuard;
use store::{ImportMode, ImportResult, Store};
use tauri::{AppHandle, Manager, State};

fn lock_store(state: &AppState) -> Result<MutexGuard<'_, Store>, String> {
    state
        .store
        .lock()
        .map_err(|_| "内部状态异常，请重启应用".to_string())
}

fn ensure_not_active(state: &AppState, id: &str) -> Result<(), String> {
    let sessions = state
        .sessions
        .lock()
        .map_err(|_| "内部状态异常，请重启应用".to_string())?;
    if sessions.contains_key(id) {
        return Err("本机正在连接该机器，请先关闭远程桌面窗口后再操作".into());
    }
    Ok(())
}

fn load_import_file(path: &str) -> Result<String, String> {
    let path = PathBuf::from(path);
    let meta = std::fs::metadata(&path).map_err(|e| format!("无法读取文件：{e}"))?;
    if !meta.is_file() {
        return Err("请选择文件而不是文件夹".into());
    }
    if meta.len() > MAX_IMPORT_BYTES as u64 {
        return Err("文件过大（最多 5 MB）".into());
    }
    let bytes = std::fs::read(&path).map_err(|e| format!("无法读取文件：{e}"))?;
    importer::decode_text(&bytes)
}

fn check_text_size(text: &str) -> Result<(), String> {
    if text.len() > MAX_IMPORT_BYTES {
        return Err("导入内容过大（最多 5 MB）".into());
    }
    Ok(())
}

#[tauri::command]
fn list_machines(state: State<AppState>) -> Result<Vec<MachineView>, String> {
    Ok(lock_store(&state)?.views())
}

#[tauri::command]
fn add_machine(state: State<AppState>, input: MachineInput) -> Result<MachineView, String> {
    lock_store(&state)?.add(input)
}

#[tauri::command]
fn update_machine(state: State<AppState>, id: String, input: MachineUpdate) -> Result<MachineView, String> {
    ensure_not_active(&state, &id)?;
    lock_store(&state)?.update(&id, input)
}

#[tauri::command]
fn delete_machine(state: State<AppState>, id: String) -> Result<(), String> {
    ensure_not_active(&state, &id)?;
    lock_store(&state)?.delete(&id)
}

#[tauri::command]
fn preview_import_file(state: State<AppState>, path: String) -> Result<ImportPreview, String> {
    let text = load_import_file(&path)?;
    let parsed = importer::parse_import(&text)?;
    Ok(lock_store(&state)?.preview_import(&parsed))
}

#[tauri::command]
fn preview_import_text(state: State<AppState>, text: String) -> Result<ImportPreview, String> {
    check_text_size(&text)?;
    let parsed = importer::parse_import(&text)?;
    Ok(lock_store(&state)?.preview_import(&parsed))
}

#[tauri::command]
fn commit_import_file(state: State<AppState>, path: String, mode: ImportMode) -> Result<ImportResult, String> {
    let text = load_import_file(&path)?;
    let parsed = importer::parse_import(&text)?;
    lock_store(&state)?.commit_import(&parsed, mode)
}

#[tauri::command]
fn commit_import_text(state: State<AppState>, text: String, mode: ImportMode) -> Result<ImportResult, String> {
    check_text_size(&text)?;
    let parsed = importer::parse_import(&text)?;
    lock_store(&state)?.commit_import(&parsed, mode)
}

#[tauri::command]
async fn probe_machine(state: State<'_, AppState>, id: String) -> Result<probe::ProbeResult, String> {
    let (ip, username, password) = {
        let store = lock_store(&state)?;
        store.credentials(&id)?
    };
    let machine_id = id.clone();
    tauri::async_runtime::spawn_blocking(move || probe::probe(&machine_id, &ip, &username, &password))
        .await
        .map_err(|e| format!("检测任务执行失败：{e}"))
}

#[tauri::command]
fn connect_machine(
    app: AppHandle,
    state: State<AppState>,
    id: String,
) -> Result<rdp::ConnectResult, String> {
    rdp::launch(&app, &state, &id)
}

#[tauri::command]
fn list_active_sessions(state: State<AppState>) -> Result<Vec<rdp::ActiveSessionView>, String> {
    rdp::active_views(&state)
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .map_err(|e| format!("无法定位应用数据目录：{e}"))?;
            std::fs::create_dir_all(&data_dir).map_err(|e| format!("无法创建应用数据目录：{e}"))?;
            let store = Store::load(data_dir.join("machines.json"))
                .map_err(std::io::Error::other)?;
            app.manage(AppState::new(store));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_machines,
            add_machine,
            update_machine,
            delete_machine,
            preview_import_file,
            preview_import_text,
            commit_import_file,
            commit_import_text,
            probe_machine,
            connect_machine,
            list_active_sessions,
        ])
        .build(tauri::generate_context!())
        .expect("error while building RD Pool")
        .run(|app_handle, event| {
            if let tauri::RunEvent::Exit = event {
                rdp::cleanup_all(app_handle);
            }
        });
}
