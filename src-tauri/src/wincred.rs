//! Windows Credential Manager helpers for one-click mstsc logon.
//!
//! mstsc reads saved credentials from the generic credential target
//! `TERMSRV/<host>`. We write that entry right before launching mstsc and
//! restore (or delete) it when the session ends, so no plaintext credential
//! ever appears on a command line or persists after the session.

use std::ffi::c_void;
use std::ptr;
use windows_sys::Win32::Foundation::{GetLastError, ERROR_NOT_FOUND};
use windows_sys::Win32::Security::Credentials::{
    CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST, CRED_PERSIST_LOCAL_MACHINE,
    CRED_TYPE_GENERIC,
};

pub const RDP_TARGET_PREFIX: &str = "TERMSRV/";

#[derive(Debug, Clone)]
pub struct CredentialBackup {
    pub existed: bool,
    pub username: String,
    pub secret: Vec<u8>,
    pub persist: CRED_PERSIST,
}

impl CredentialBackup {
    fn none() -> Self {
        Self {
            existed: false,
            username: String::new(),
            secret: Vec::new(),
            persist: CRED_PERSIST_LOCAL_MACHINE,
        }
    }
}

pub fn rdp_target(ip: &str) -> String {
    format!("{RDP_TARGET_PREFIX}{ip}")
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe fn wide_ptr_to_string(ptr: *const u16) -> String {
    if ptr.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    while *ptr.add(len) != 0 {
        len += 1;
    }
    String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len))
}

fn read_raw(target: &str) -> Result<Option<CredentialBackup>, String> {
    let target_w = to_wide(target);
    let mut pcred: *mut CREDENTIALW = ptr::null_mut();
    let ok = unsafe { CredReadW(target_w.as_ptr(), CRED_TYPE_GENERIC, 0, &mut pcred) };
    if ok == 0 {
        let code = unsafe { GetLastError() };
        if code == ERROR_NOT_FOUND {
            return Ok(None);
        }
        return Err(format!("读取 Windows 凭据失败（错误码 {code}）"));
    }
    let backup = unsafe {
        let cred = &*pcred;
        let username = wide_ptr_to_string(cred.UserName);
        let secret = if cred.CredentialBlob.is_null() || cred.CredentialBlobSize == 0 {
            Vec::new()
        } else {
            std::slice::from_raw_parts(cred.CredentialBlob, cred.CredentialBlobSize as usize).to_vec()
        };
        CredentialBackup {
            existed: true,
            username,
            secret,
            persist: cred.Persist,
        }
    };
    unsafe { CredFree(pcred as *mut c_void) };
    Ok(Some(backup))
}

fn write_raw(target: &str, username: &str, secret: &[u8], persist: CRED_PERSIST) -> Result<(), String> {
    let mut target_w = to_wide(target);
    let mut user_w = to_wide(username);
    let mut secret_copy = secret.to_vec();
    let mut cred: CREDENTIALW = unsafe { std::mem::zeroed() };
    cred.Type = CRED_TYPE_GENERIC;
    cred.TargetName = target_w.as_mut_ptr();
    cred.CredentialBlobSize = secret_copy.len() as u32;
    cred.CredentialBlob = if secret_copy.is_empty() {
        ptr::null_mut()
    } else {
        secret_copy.as_mut_ptr()
    };
    cred.Persist = persist;
    cred.UserName = user_w.as_mut_ptr();

    let ok = unsafe { CredWriteW(&cred, 0) };
    if ok == 0 {
        let code = unsafe { GetLastError() };
        let hint = match code {
            87 => "密码过长或凭据参数无效",
            1312 => "Windows 凭据管理器不可用，请确认当前登录会话有效",
            5 => "没有权限写入 Windows 凭据管理器",
            _ => "写入 Windows 凭据管理器失败",
        };
        return Err(format!("{hint}（错误码 {code}）"));
    }
    Ok(())
}

fn delete_raw(target: &str) -> Result<(), String> {
    let target_w = to_wide(target);
    let ok = unsafe { CredDeleteW(target_w.as_ptr(), CRED_TYPE_GENERIC, 0) };
    if ok == 0 {
        let code = unsafe { GetLastError() };
        if code != ERROR_NOT_FOUND {
            return Err(format!("清理 Windows 凭据失败（错误码 {code}）"));
        }
    }
    Ok(())
}

/// Writes the RDP credential for `ip`, returning the previous entry (if any)
/// so it can be restored when the RDP session ends.
pub fn write_rdp_credential(ip: &str, username: &str, password: &str) -> Result<CredentialBackup, String> {
    let target = rdp_target(ip);
    let backup = read_raw(&target)?.unwrap_or_else(CredentialBackup::none);
    write_raw(&target, username, password.as_bytes(), CRED_PERSIST_LOCAL_MACHINE)?;
    Ok(backup)
}

/// Restores the credential state that existed before `write_rdp_credential`.
pub fn restore_rdp_credential(ip: &str, backup: &CredentialBackup) -> Result<(), String> {
    let target = rdp_target(ip);
    if backup.existed {
        write_raw(&target, &backup.username, &backup.secret, backup.persist)
    } else {
        delete_raw(&target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_roundtrip_preserves_username_and_blob() {
        let target = format!("RD Pool Test/{}", uuid::Uuid::new_v4());
        assert!(read_raw(&target).unwrap().is_none());

        write_raw(&target, "demo\\user", b"p@ss word", CRED_PERSIST_LOCAL_MACHINE).unwrap();
        let saved = read_raw(&target).unwrap().unwrap();
        assert!(saved.existed);
        assert_eq!(saved.username, "demo\\user");
        assert_eq!(saved.secret, b"p@ss word");

        write_raw(&target, "other", b"new-secret", saved.persist).unwrap();
        let replaced = read_raw(&target).unwrap().unwrap();
        assert_eq!(replaced.username, "other");
        assert_eq!(replaced.secret, b"new-secret");

        delete_raw(&target).unwrap();
        assert!(read_raw(&target).unwrap().is_none());
        // Deleting a missing entry is a no-op.
        delete_raw(&target).unwrap();
    }

    #[test]
    fn rdp_backup_restore_cycle() {
        // Documentation range address, never a real machine.
        let ip = "203.0.113.254";
        let target = rdp_target(ip);
        assert_eq!(target, "TERMSRV/203.0.113.254");
        let _ = delete_raw(&target);

        let backup = write_rdp_credential(ip, "Administrator", "Example-Pass-01").unwrap();
        assert!(!backup.existed);
        let stored = read_raw(&target).unwrap().unwrap();
        assert_eq!(stored.username, "Administrator");
        assert_eq!(stored.secret, b"Example-Pass-01");

        restore_rdp_credential(ip, &backup).unwrap();
        assert!(read_raw(&target).unwrap().is_none());
    }
}
