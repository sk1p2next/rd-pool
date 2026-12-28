//! Idle detection: TCP reachability on 3389 followed by a remote WTS session query.

use crate::models::now_ms;
use serde::Serialize;
use std::io::ErrorKind;
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, HANDLE};
use windows_sys::Win32::Security::{
    ImpersonateLoggedOnUser, LogonUserW, RevertToSelf, LOGON32_LOGON_NEW_CREDENTIALS,
    LOGON32_PROVIDER_WINNT50,
};
use windows_sys::Win32::System::RemoteDesktop::{
    WTSActive, WTSCloseServer, WTSConnectQuery, WTSConnected, WTSDisconnected, WTSEnumerateSessionsW,
    WTSFreeMemory, WTSIdle, WTSOpenServerW, WTSQuerySessionInformationW, WTSShadow, WTSUserName,
    WTS_SESSION_INFOW,
};

pub const RDP_PORT: u16 = 3389;
const TCP_TIMEOUT_MS: u64 = 2500;
const WTS_TIMEOUT_MS: u64 = 6000;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionInfo {
    pub session_id: u32,
    pub username: Option<String>,
    pub state: String,
    pub station: Option<String>,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProbeResult {
    pub machine_id: String,
    /// idle | busy | offline | unknown
    pub state: String,
    pub checked_at: u64,
    pub latency_ms: Option<u32>,
    pub sessions: Vec<SessionInfo>,
    pub reason: Option<String>,
    pub code: Option<String>,
}

#[derive(Debug, Clone)]
struct WtsFailure {
    stage: &'static str,
    code: u32,
}

impl WtsFailure {
    fn new(stage: &'static str, code: u32) -> Self {
        Self { stage, code }
    }

    fn classify(&self) -> (&'static str, String) {
        let code = self.code;
        let with_code = |msg: &str| format!("{msg}（错误码 {code}）");
        match self.stage {
            "logon" => match code {
                1326 => (
                    "logon_failed",
                    with_code("登录失败：用户名或密码可能不正确；域账号请使用 DOMAIN\\用户名 或 用户名@域"),
                ),
                1327 | 1330 | 1331 | 1909 => (
                    "logon_failed",
                    with_code("登录失败：账号受限、已禁用或密码状态异常"),
                ),
                87 | 5 => (
                    "logon_failed",
                    with_code("无法使用所填凭据发起会话探测（用户名格式可能不正确）"),
                ),
                1312 => (
                    "logon_failed",
                    with_code("当前 Windows 登录会话不可用，无法发起会话探测"),
                ),
                _ => ("logon_failed", with_code("无法使用所填凭据发起会话探测")),
            },
            "impersonate" => (
                "wts_failed",
                with_code("无法模拟所填凭据执行会话探测"),
            ),
            _ => match code {
                5 => (
                    "wts_access_denied",
                    with_code("账号无权查询远程会话（通常需要管理员或会话查询权限）"),
                ),
                53 | 67 | 1722 => (
                    "wts_rpc_unavailable",
                    with_code("目标 RPC 服务不可达（TCP 135 或动态端口可能被防火墙拦截）"),
                ),
                1723 | 1724 | 1725 | 1726 | 1727 | 1728 | 1747 => (
                    "wts_rpc_failed",
                    with_code("远程会话查询 RPC 调用失败（可能被防火墙拦截或服务未就绪）"),
                ),
                1326 => (
                    "logon_failed",
                    with_code("登录失败：用户名或密码可能不正确；域账号请使用 DOMAIN\\用户名 或 用户名@域"),
                ),
                1330 | 1331 | 1909 | 1327 => (
                    "logon_failed",
                    with_code("登录失败：账号受限、已禁用或密码状态异常"),
                ),
                87 => ("wts_failed", with_code("会话探测参数无效")),
                _ => ("wts_failed", with_code("远程会话查询失败")),
            },
        }
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Split a username into the domain and account used for network logon.
///
/// * `DOMAIN\user` -> (`DOMAIN`, `user`)
/// * `.\user` or `user` -> target IP as domain (local account on the jump host)
/// * `user@domain` -> (None, full UPN)
pub fn split_username(raw: &str, target_ip: &str) -> (Option<String>, String) {
    let s = raw.trim();
    if let Some((domain, user)) = s.split_once('\\') {
        let domain = domain.trim();
        let domain = if domain.is_empty() || domain == "." {
            target_ip.to_string()
        } else {
            domain.to_string()
        };
        (Some(domain), user.trim().to_string())
    } else if s.contains('@') {
        (None, s.to_string())
    } else {
        (Some(target_ip.to_string()), s.to_string())
    }
}

fn state_label(state: i32) -> Option<&'static str> {
    if state == WTSActive {
        Some("active")
    } else if state == WTSConnected {
        Some("connected")
    } else if state == WTSConnectQuery {
        Some("connecting")
    } else if state == WTSShadow {
        Some("shadow")
    } else if state == WTSDisconnected {
        Some("disconnected")
    } else if state == WTSIdle {
        Some("idle")
    } else {
        None
    }
}

struct ImpersonationGuard {
    token: HANDLE,
}

impl Drop for ImpersonationGuard {
    fn drop(&mut self) {
        unsafe {
            RevertToSelf();
            let _ = CloseHandle(self.token);
        }
    }
}

unsafe fn wide_ptr_to_string(ptr: *const u16) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    let mut len = 0usize;
    while *ptr.add(len) != 0 {
        len += 1;
    }
    if len == 0 {
        return None;
    }
    Some(String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len)))
}

unsafe fn query_session_string(server: HANDLE, session_id: u32, info: i32) -> Option<String> {
    let mut buffer: *mut u16 = std::ptr::null_mut();
    let mut bytes: u32 = 0;
    let ok = WTSQuerySessionInformationW(server, session_id, info, &mut buffer, &mut bytes);
    if ok == 0 || buffer.is_null() {
        return None;
    }
    let mut len = (bytes as usize) / 2;
    while len > 0 && *buffer.add(len - 1) == 0 {
        len -= 1;
    }
    let value = if len == 0 {
        None
    } else {
        Some(String::from_utf16_lossy(std::slice::from_raw_parts(buffer, len)))
    };
    WTSFreeMemory(buffer as *mut core::ffi::c_void);
    value
}

unsafe fn enumerate_sessions(server: HANDLE) -> Result<Vec<SessionInfo>, WtsFailure> {
    let mut p_sessions: *mut WTS_SESSION_INFOW = std::ptr::null_mut();
    let mut count: u32 = 0;
    let ok = WTSEnumerateSessionsW(server, 0, 1, &mut p_sessions, &mut count);
    if ok == 0 {
        return Err(WtsFailure::new("enumerate", GetLastError()));
    }

    let mut sessions = Vec::new();
    if !p_sessions.is_null() {
        let slice = std::slice::from_raw_parts(p_sessions, count as usize);
        for session in slice {
            // Session 0 is the non-interactive services session.
            if session.SessionId == 0 {
                continue;
            }
            let Some(state) = state_label(session.State) else {
                continue;
            };
            let station = wide_ptr_to_string(session.pWinStationName);
            let username = query_session_string(server, session.SessionId, WTSUserName);
            if state == "idle" && username.is_none() {
                continue;
            }
            let kind = match station.as_deref() {
                Some(s) if s.to_ascii_lowercase().starts_with("rdp-tcp") => "rdp",
                Some(s) if s.eq_ignore_ascii_case("console") => "console",
                _ => "other",
            };
            sessions.push(SessionInfo {
                session_id: session.SessionId,
                username,
                state: state.to_string(),
                station,
                kind: kind.to_string(),
            });
        }
    }
    WTSFreeMemory(p_sessions as *mut core::ffi::c_void);
    Ok(sessions)
}

fn query_remote_sessions(ip: &str, username: &str, password: &str) -> Result<Vec<SessionInfo>, WtsFailure> {
    let (domain, user) = split_username(username, ip);
    if user.is_empty() {
        return Err(WtsFailure::new("logon", 87));
    }
    let user_w = to_wide(&user);
    let domain_w = domain.as_deref().map(to_wide);
    let pass_w = to_wide(password);
    let ip_w = to_wide(ip);

    let mut token: HANDLE = std::ptr::null_mut();
    let domain_ptr = domain_w
        .as_ref()
        .map(|v| v.as_ptr())
        .unwrap_or(std::ptr::null());
    let ok = unsafe {
        LogonUserW(
            user_w.as_ptr(),
            domain_ptr,
            pass_w.as_ptr(),
            LOGON32_LOGON_NEW_CREDENTIALS,
            LOGON32_PROVIDER_WINNT50,
            &mut token,
        )
    };
    if ok == 0 {
        return Err(WtsFailure::new("logon", unsafe { GetLastError() }));
    }
    let guard = ImpersonationGuard { token };
    let ok = unsafe { ImpersonateLoggedOnUser(guard.token) };
    if ok == 0 {
        return Err(WtsFailure::new("impersonate", unsafe { GetLastError() }));
    }

    let server = unsafe { WTSOpenServerW(ip_w.as_ptr()) };
    if server.is_null() {
        return Err(WtsFailure::new("open", unsafe { GetLastError() }));
    }
    let result = unsafe { enumerate_sessions(server) };
    unsafe { WTSCloseServer(server) };
    result
}

fn check_tcp(ip: Ipv4Addr, port: u16, timeout: Duration) -> Result<u32, (ErrorKind, String)> {
    let addr = SocketAddr::from((ip, port));
    let started = Instant::now();
    match TcpStream::connect_timeout(&addr, timeout) {
        Ok(stream) => {
            let elapsed = started.elapsed().as_millis().min(u32::MAX as u128) as u32;
            drop(stream);
            Ok(elapsed)
        }
        Err(e) => Err((e.kind(), e.to_string())),
    }
}

fn unknown(machine_id: &str, checked_at: u64, latency_ms: Option<u32>, code: &str, reason: String) -> ProbeResult {
    ProbeResult {
        machine_id: machine_id.to_string(),
        state: "unknown".into(),
        checked_at,
        latency_ms,
        sessions: Vec::new(),
        reason: Some(reason),
        code: Some(code.to_string()),
    }
}

pub fn probe(machine_id: &str, ip: &str, username: &str, password: &str) -> ProbeResult {
    let checked_at = now_ms();
    let parsed: Ipv4Addr = match ip.parse() {
        Ok(v) => v,
        Err(_) => {
            return ProbeResult {
                machine_id: machine_id.to_string(),
                state: "offline".into(),
                checked_at,
                latency_ms: None,
                sessions: Vec::new(),
                reason: Some("IP 地址格式无效".into()),
                code: Some("invalid_ip".into()),
            }
        }
    };

    let latency = match check_tcp(parsed, RDP_PORT, Duration::from_millis(TCP_TIMEOUT_MS)) {
        Ok(ms) => ms,
        Err((kind, raw)) => {
            let (code, reason) = match kind {
                ErrorKind::TimedOut => (
                    "tcp_timeout",
                    "连接超时：机器可能已关机，或网络/防火墙不通".to_string(),
                ),
                ErrorKind::ConnectionRefused => (
                    "tcp_refused",
                    "RDP 端口 3389 拒绝连接：远程桌面可能未开启".to_string(),
                ),
                _ => ("tcp_error", format!("无法连接 RDP 端口 3389：{raw}")),
            };
            return ProbeResult {
                machine_id: machine_id.to_string(),
                state: "offline".into(),
                checked_at,
                latency_ms: None,
                sessions: Vec::new(),
                reason: Some(reason),
                code: Some(code.to_string()),
            };
        }
    };

    // Run the blocking RPC query on a worker thread so a filtered RPC port cannot
    // stall the probe forever.
    let (tx, rx) = mpsc::channel();
    let ip_owned = ip.to_string();
    let user_owned = username.to_string();
    let pass_owned = password.to_string();
    std::thread::spawn(move || {
        let _ = tx.send(query_remote_sessions(&ip_owned, &user_owned, &pass_owned));
    });

    match rx.recv_timeout(Duration::from_millis(WTS_TIMEOUT_MS)) {
        Ok(Ok(sessions)) => {
            if sessions.is_empty() {
                ProbeResult {
                    machine_id: machine_id.to_string(),
                    state: "idle".into(),
                    checked_at,
                    latency_ms: Some(latency),
                    sessions,
                    reason: None,
                    code: None,
                }
            } else {
                ProbeResult {
                    machine_id: machine_id.to_string(),
                    state: "busy".into(),
                    checked_at,
                    latency_ms: Some(latency),
                    sessions,
                    reason: None,
                    code: None,
                }
            }
        }
        Ok(Err(failure)) => {
            let (code, reason) = failure.classify();
            unknown(machine_id, checked_at, Some(latency), code, reason)
        }
        Err(_) => unknown(
            machine_id,
            checked_at,
            Some(latency),
            "wts_timeout",
            "会话探测超时：目标 RPC 端口可能被防火墙拦截，或远程桌面服务响应过慢".into(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn username_split_variants() {
        assert_eq!(
            split_username("Administrator", "192.0.2.10"),
            (Some("192.0.2.10".into()), "Administrator".into())
        );
        assert_eq!(
            split_username(".\\Administrator", "192.0.2.10"),
            (Some("192.0.2.10".into()), "Administrator".into())
        );
        assert_eq!(
            split_username("CORP\\alice", "192.0.2.10"),
            (Some("CORP".into()), "alice".into())
        );
        assert_eq!(
            split_username("alice@corp.example", "192.0.2.10"),
            (None, "alice@corp.example".into())
        );
    }

    #[test]
    fn session_state_mapping() {
        assert_eq!(state_label(WTSActive), Some("active"));
        assert_eq!(state_label(WTSDisconnected), Some("disconnected"));
        assert_eq!(state_label(WTSConnected), Some("connected"));
        assert_eq!(state_label(WTSShadow), Some("shadow"));
        assert_eq!(state_label(WTSIdle), Some("idle"));
        // Listener / down / init / reset states are not user sessions.
        assert_eq!(state_label(6), None);
        assert_eq!(state_label(7), None);
        assert_eq!(state_label(8), None);
        assert_eq!(state_label(9), None);
    }

    #[test]
    fn wts_error_classification() {
        let (code, msg) = WtsFailure::new("enumerate", 5).classify();
        assert_eq!(code, "wts_access_denied");
        assert!(msg.contains("无权"));
        let (code, _) = WtsFailure::new("enumerate", 1722).classify();
        assert_eq!(code, "wts_rpc_unavailable");
        let (code, _) = WtsFailure::new("logon", 1326).classify();
        assert_eq!(code, "logon_failed");
    }

    #[test]
    fn tcp_check_reachable_and_closed() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let ms = check_tcp(Ipv4Addr::LOCALHOST, port, Duration::from_millis(1000)).unwrap();
        assert!(ms < 1000);
        drop(listener);
        let closed = check_tcp(Ipv4Addr::LOCALHOST, port, Duration::from_millis(500));
        assert!(closed.is_err());
    }

    #[test]
    fn local_wts_enumeration_works() {
        // Exercises the WTS FFI against the local machine (equivalent to `qwinsta /server:127.0.0.1`).
        let name = to_wide("127.0.0.1");
        let server = unsafe { WTSOpenServerW(name.as_ptr()) };
        assert!(!server.is_null(), "WTSOpenServerW failed: {}", unsafe { GetLastError() });
        let sessions = unsafe { enumerate_sessions(server) };
        unsafe { WTSCloseServer(server) };
        let sessions = sessions.expect("local WTS enumeration should succeed");
        assert!(
            sessions.iter().any(|s| s.username.is_some()),
            "expected at least one interactive session, got {sessions:?}"
        );
    }
}
