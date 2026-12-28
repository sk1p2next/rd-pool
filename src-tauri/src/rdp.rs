//! One-click RDP launch: temporary Credential Manager entry + mstsc.exe.

use crate::models::now_ms;
use crate::state::AppState;
use crate::wincred::{self, CredentialBackup};
use serde::Serialize;
use std::process::Command;
use tauri::{AppHandle, Emitter, Manager};

#[derive(Debug, Clone)]
pub struct ActiveSession {
    pub machine_id: String,
    pub ip: String,
    pub pid: u32,
    pub backup: CredentialBackup,
    pub started_at: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectResult {
    pub machine_id: String,
    pub ip: String,
    pub pid: u32,
    pub started_at: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveSessionView {
    pub machine_id: String,
    pub ip: String,
    pub pid: u32,
    pub started_at: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionEnded {
    pub machine_id: String,
    pub ip: String,
    pub exit_code: Option<i32>,
}

pub fn launch(app: &AppHandle, state: &AppState, machine_id: &str) -> Result<ConnectResult, String> {
    let (ip, username, password) = {
        let store = state
            .store
            .lock()
            .map_err(|_| "内部状态异常，请重启应用".to_string())?;
        store.credentials(machine_id)?
    };

    let mut sessions = state
        .sessions
        .lock()
        .map_err(|_| "内部状态异常，请重启应用".to_string())?;
    if sessions.contains_key(machine_id) || sessions.values().any(|s| s.ip == ip) {
        return Err("本机已打开该机器的远程桌面会话，请先关闭现有窗口".into());
    }

    let backup = wincred::write_rdp_credential(&ip, &username, &password)?;
    let mut child = match Command::new("mstsc.exe").arg(format!("/v:{ip}")).spawn() {
        Ok(child) => child,
        Err(e) => {
            let _ = wincred::restore_rdp_credential(&ip, &backup);
            return Err(format!("无法启动远程桌面客户端 mstsc.exe：{e}"));
        }
    };

    let pid = child.id();
    let started_at = now_ms();
    sessions.insert(
        machine_id.to_string(),
        ActiveSession {
            machine_id: machine_id.to_string(),
            ip: ip.clone(),
            pid,
            backup,
            started_at,
        },
    );
    drop(sessions);

    let app_handle = app.clone();
    let machine_id_owned = machine_id.to_string();
    std::thread::spawn(move || {
        let exit_code = child.wait().ok().and_then(|status| status.code());
        let state = app_handle.state::<AppState>();
        let removed = {
            let mut sessions = match state.sessions.lock() {
                Ok(guard) => guard,
                Err(_) => return,
            };
            if sessions.get(&machine_id_owned).map(|s| s.pid) == Some(pid) {
                sessions.remove(&machine_id_owned)
            } else {
                None
            }
        };
        if let Some(session) = removed {
            let _ = wincred::restore_rdp_credential(&session.ip, &session.backup);
            let _ = app_handle.emit(
                "session-ended",
                SessionEnded {
                    machine_id: session.machine_id,
                    ip: session.ip,
                    exit_code,
                },
            );
        }
    });

    Ok(ConnectResult {
        machine_id: machine_id.to_string(),
        ip,
        pid,
        started_at,
    })
}

pub fn active_views(state: &AppState) -> Result<Vec<ActiveSessionView>, String> {
    let sessions = state
        .sessions
        .lock()
        .map_err(|_| "内部状态异常，请重启应用".to_string())?;
    Ok(sessions
        .values()
        .map(|s| ActiveSessionView {
            machine_id: s.machine_id.clone(),
            ip: s.ip.clone(),
            pid: s.pid,
            started_at: s.started_at,
        })
        .collect())
}

/// Restores/deletes every temporary credential this app wrote. Called on app exit.
pub fn cleanup_all(app: &AppHandle) {
    let state = app.state::<AppState>();
    let drained: Vec<ActiveSession> = match state.sessions.lock() {
        Ok(mut sessions) => sessions.drain().map(|(_, s)| s).collect(),
        Err(_) => return,
    };
    for session in drained {
        let _ = wincred::restore_rdp_credential(&session.ip, &session.backup);
    }
}
