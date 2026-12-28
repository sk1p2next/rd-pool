use serde::{Deserialize, Serialize};
use std::net::Ipv4Addr;
use std::time::{SystemTime, UNIX_EPOCH};

pub const MAX_MACHINES: usize = 5000;
pub const MAX_IMPORT_BYTES: usize = 5 * 1024 * 1024;

/// Machine record as persisted on disk. The password only exists as a DPAPI blob.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredMachine {
    pub id: String,
    pub name: String,
    pub ip: String,
    pub username: String,
    pub password_enc: String,
    pub remark: String,
    pub created_at: u64,
    pub updated_at: u64,
}

/// Sanitized machine record sent to the frontend. Passwords never leave the backend.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MachineView {
    pub id: String,
    pub name: String,
    pub ip: String,
    pub username: String,
    pub remark: String,
    pub has_password: bool,
    pub created_at: u64,
    pub updated_at: u64,
}

impl From<&StoredMachine> for MachineView {
    fn from(m: &StoredMachine) -> Self {
        Self {
            id: m.id.clone(),
            name: m.name.clone(),
            ip: m.ip.clone(),
            username: m.username.clone(),
            remark: m.remark.clone(),
            has_password: !m.password_enc.is_empty(),
            created_at: m.created_at,
            updated_at: m.updated_at,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MachineInput {
    #[serde(default)]
    pub name: Option<String>,
    pub ip: String,
    pub username: String,
    pub password: String,
    #[serde(default)]
    pub remark: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MachineUpdate {
    #[serde(default)]
    pub name: Option<String>,
    pub ip: String,
    pub username: String,
    #[serde(default)]
    pub password: Option<String>,
    #[serde(default)]
    pub remark: Option<String>,
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn normalize_ipv4(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("缺少 IP 地址".into());
    }
    let parsed: Ipv4Addr = trimmed
        .parse()
        .map_err(|_| "IP 地址格式不正确（示例：192.0.2.10）".to_string())?;
    Ok(parsed.to_string())
}

pub fn clean_name(raw: Option<&str>) -> Result<String, String> {
    let s = raw.unwrap_or("").trim().to_string();
    if s.chars().count() > 60 {
        return Err("名称不能超过 60 个字符".into());
    }
    if s.chars().any(|c| c.is_control()) {
        return Err("名称不能包含换行或控制字符".into());
    }
    Ok(s)
}

pub fn clean_remark(raw: Option<&str>) -> Result<String, String> {
    let s = raw.unwrap_or("").trim().to_string();
    if s.chars().count() > 200 {
        return Err("备注不能超过 200 个字符".into());
    }
    if s.chars().any(|c| c.is_control() && c != '\t') {
        return Err("备注不能包含换行或控制字符".into());
    }
    Ok(s)
}

pub fn clean_username(raw: &str) -> Result<String, String> {
    let s = raw.trim().to_string();
    if s.is_empty() {
        return Err("缺少用户名".into());
    }
    if s.chars().count() > 128 {
        return Err("用户名不能超过 128 个字符".into());
    }
    if s.chars().any(|c| c.is_control()) {
        return Err("用户名不能包含换行或控制字符".into());
    }
    Ok(s)
}

pub fn validate_password(raw: &str) -> Result<(), String> {
    if raw.is_empty() {
        return Err("缺少密码".into());
    }
    if raw.len() > 1024 {
        return Err("密码过长（最多 1024 字节）".into());
    }
    if raw.contains('\0') {
        return Err("密码不能包含空字符".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ipv4_validation() {
        assert_eq!(normalize_ipv4(" 192.0.2.10 ").unwrap(), "192.0.2.10");
        assert!(normalize_ipv4("192.0.2.256").is_err());
        assert!(normalize_ipv4("192.0.2").is_err());
        assert!(normalize_ipv4("example.com").is_err());
        assert!(normalize_ipv4("").is_err());
    }

    #[test]
    fn name_and_remark_limits() {
        assert!(clean_name(Some(&"a".repeat(60))).is_ok());
        assert!(clean_name(Some(&"a".repeat(61))).is_err());
        assert!(clean_name(Some("bad\nname")).is_err());
        assert!(clean_remark(Some(&"备".repeat(200))).is_ok());
        assert!(clean_remark(Some(&"备".repeat(201))).is_err());
    }

    #[test]
    fn password_is_not_trimmed() {
        assert!(validate_password(" pass with spaces ").is_ok());
        assert!(validate_password("").is_err());
        assert!(validate_password(&"x".repeat(1025)).is_err());
    }
}
