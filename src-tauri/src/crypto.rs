//! Password encryption at rest using Windows DPAPI (current-user scope).

use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use windows_sys::Win32::Foundation::{GetLastError, LocalFree};
use windows_sys::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN,
};

/// Application-specific entropy so the blobs are bound to RD Pool.
const ENTROPY: &[u8] = b"rd-pool.dpapi.v1";

fn blob(bytes: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_ptr() as *mut u8,
    }
}

pub fn protect(plain: &str) -> Result<Vec<u8>, String> {
    if plain.is_empty() {
        return Err("密码不能为空".into());
    }
    let input = blob(plain.as_bytes());
    let entropy = blob(ENTROPY);
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    let ok = unsafe {
        CryptProtectData(
            &input,
            std::ptr::null(),
            &entropy,
            std::ptr::null_mut(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    if ok == 0 {
        let code = unsafe { GetLastError() };
        return Err(format!("Windows DPAPI 加密失败（错误码 {code}）"));
    }
    let result = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec() };
    unsafe {
        LocalFree(output.pbData as *mut core::ffi::c_void);
    }
    Ok(result)
}

pub fn unprotect(encrypted: &[u8]) -> Result<Vec<u8>, String> {
    if encrypted.is_empty() {
        return Err("已保存的密码为空".into());
    }
    let input = blob(encrypted);
    let entropy = blob(ENTROPY);
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: std::ptr::null_mut(),
    };
    let ok = unsafe {
        CryptUnprotectData(
            &input,
            std::ptr::null_mut(),
            &entropy,
            std::ptr::null_mut(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    if ok == 0 {
        return Err("无法解密已保存的密码（数据可能来自其他 Windows 账户或已损坏），请重新设置密码".into());
    }
    let result = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec() };
    unsafe {
        LocalFree(output.pbData as *mut core::ffi::c_void);
    }
    Ok(result)
}

pub fn protect_b64(plain: &str) -> Result<String, String> {
    Ok(B64.encode(protect(plain)?))
}

pub fn unprotect_b64(encoded: &str) -> Result<String, String> {
    let raw = B64
        .decode(encoded)
        .map_err(|_| "已保存的密码数据格式无效，请重新设置密码".to_string())?;
    let plain = unprotect(&raw)?;
    String::from_utf8(plain).map_err(|_| "已保存的密码数据无法解析，请重新设置密码".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_ascii_and_unicode() {
        for secret in ["Example-Pass-01", "带空格 的密码 !@#$%^&*()", "密码-🔐-тест"] {
            let enc = protect_b64(secret).unwrap();
            assert_ne!(enc, secret);
            assert_eq!(unprotect_b64(&enc).unwrap(), secret);
        }
    }

    #[test]
    fn tampered_blob_is_rejected() {
        let enc = protect_b64("Example-Pass-01").unwrap();
        let mut raw = B64.decode(&enc).unwrap();
        let last = raw.len() - 1;
        raw[last] ^= 0xFF;
        let tampered = B64.encode(raw);
        assert!(unprotect_b64(&tampered).is_err());
    }

    #[test]
    fn empty_password_is_rejected() {
        assert!(protect("").is_err());
    }
}
