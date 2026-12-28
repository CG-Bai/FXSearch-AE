use std::ptr::{null, null_mut};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

pub const GITHUB_API_HOST: &str = "api.github.com";
pub const GITHUB_API_PATH: &str = "/repos/CG-Bai/FXSearch-AE/releases/latest";
pub const GITHUB_RELEASES_URL: &str = "https://github.com/CG-Bai/FXSearch-AE/releases";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const AUTO_CHECK_INTERVAL_SECS: u64 = 24 * 60 * 60;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub latest_version: String,
    pub html_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateCheckState {
    Idle,
    Checking,
    UpToDate,
    UpdateAvailable {
        latest_version: String,
        html_url: String,
    },
    Failed(String),
}

pub fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn should_auto_check(auto_enabled: bool, last_check_ts: u64, now_ts: u64) -> bool {
    if !auto_enabled {
        return false;
    }
    now_ts.saturating_sub(last_check_ts) >= AUTO_CHECK_INTERVAL_SECS
}

/// Parses a semver-like version string (e.g. `"v1.2.0"`, `"1.10.3-beta.1"`) into `(major, minor, patch)`.
pub fn parse_semver(raw: &str) -> Option<(u32, u32, u32)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next()?.trim();
    if core.is_empty() {
        return None;
    }
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u32>().ok()?;
    let minor = parts.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
    let patch = parts.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
    Some((major, minor, patch))
}

pub fn normalize_version_tag(raw: &str) -> String {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    if trimmed.is_empty() {
        CURRENT_VERSION.to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn is_newer_version(latest: &str, current: &str) -> bool {
    match (parse_semver(latest), parse_semver(current)) {
        (Some(l), Some(c)) => l > c,
        _ => false,
    }
}

pub fn parse_github_release_json(body: &str) -> Result<ReleaseInfo, String> {
    let val: Value =
        serde_json::from_str(body).map_err(|e| format!("Invalid GitHub JSON: {}", e))?;
    let tag = val
        .get("tag_name")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Missing tag_name in release response".to_string())?;
    let latest_version = normalize_version_tag(tag);
    if parse_semver(&latest_version).is_none() {
        return Err(format!("Unrecognized version tag: {}", tag));
    }
    let html_url = val
        .get("html_url")
        .and_then(|v| v.as_str())
        .filter(|u| u.starts_with("https://github.com/CG-Bai/FXSearch-AE"))
        .unwrap_or(GITHUB_RELEASES_URL)
        .to_string();

    Ok(ReleaseInfo {
        latest_version,
        html_url,
    })
}

#[cfg(windows)]
fn to_wide(s: &str) -> Vec<u16> {
    let mut v: Vec<u16> = s.encode_utf16().collect();
    v.push(0);
    v
}

#[cfg(windows)]
struct WinHttpHandle(*mut core::ffi::c_void);

#[cfg(windows)]
impl Drop for WinHttpHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = windows_sys::Win32::Networking::WinHttp::WinHttpCloseHandle(self.0);
            }
        }
    }
}

/// Fetches the latest GitHub Release metadata via native Windows WinHTTP (respects system proxy, zero external deps).
#[cfg(windows)]
pub fn fetch_latest_release() -> Result<ReleaseInfo, String> {
    use windows_sys::Win32::Networking::WinHttp::{
        WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
        WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
        WinHttpSetTimeouts, INTERNET_DEFAULT_HTTPS_PORT, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
        WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_QUERY_FLAG_NUMBER,
        WINHTTP_QUERY_STATUS_CODE,
    };

    unsafe {
        let ua = to_wide(&format!("FXSearch-AE/{}", CURRENT_VERSION));
        let mut hsession = WinHttpOpen(
            ua.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        );
        if hsession.is_null() {
            hsession = WinHttpOpen(
                ua.as_ptr(),
                WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
                null(),
                null(),
                0,
            );
        }
        if hsession.is_null() {
            return Err("WinHttpOpen failed".to_string());
        }
        let session = WinHttpHandle(hsession);

        // Short timeouts so background checks never hang
        let _ = WinHttpSetTimeouts(session.0, 4000, 4000, 4000, 5000);

        let host_w = to_wide(GITHUB_API_HOST);
        let hconnect = WinHttpConnect(session.0, host_w.as_ptr(), INTERNET_DEFAULT_HTTPS_PORT, 0);
        if hconnect.is_null() {
            return Err("WinHttpConnect failed".to_string());
        }
        let connect = WinHttpHandle(hconnect);

        let verb_w = to_wide("GET");
        let path_w = to_wide(GITHUB_API_PATH);
        let hrequest = WinHttpOpenRequest(
            connect.0,
            verb_w.as_ptr(),
            path_w.as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        );
        if hrequest.is_null() {
            return Err("WinHttpOpenRequest failed".to_string());
        }
        let request = WinHttpHandle(hrequest);

        let headers = to_wide("Accept: application/vnd.github+json\r\n");
        let sent = WinHttpSendRequest(
            request.0,
            headers.as_ptr(),
            (headers.len() - 1) as u32,
            null(),
            0,
            0,
            0,
        );
        if sent == 0 {
            return Err("Network unreachable".to_string());
        }

        if WinHttpReceiveResponse(request.0, null_mut()) == 0 {
            return Err("No response from GitHub".to_string());
        }

        let mut status_code: u32 = 0;
        let mut status_size: u32 = std::mem::size_of::<u32>() as u32;
        let _ = WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            &mut status_code as *mut u32 as *mut core::ffi::c_void,
            &mut status_size,
            null_mut(),
        );
        if status_code == 404 {
            return Err("No published release found".to_string());
        }
        if status_code != 200 {
            return Err(format!("HTTP {}", status_code));
        }

        const MAX_BODY_BYTES: usize = 256 * 1024;
        let mut body: Vec<u8> = Vec::with_capacity(4096);
        loop {
            let mut avail: u32 = 0;
            if WinHttpQueryDataAvailable(request.0, &mut avail) == 0 || avail == 0 {
                break;
            }
            let remaining = MAX_BODY_BYTES.saturating_sub(body.len());
            if remaining == 0 {
                break;
            }
            let to_read = (avail as usize).min(remaining);
            let mut chunk = vec![0u8; to_read];
            let mut read: u32 = 0;
            if WinHttpReadData(
                request.0,
                chunk.as_mut_ptr() as *mut core::ffi::c_void,
                to_read as u32,
                &mut read,
            ) == 0
                || read == 0
            {
                break;
            }
            body.extend_from_slice(&chunk[..read as usize]);
        }

        let body_str = String::from_utf8_lossy(&body);
        parse_github_release_json(&body_str)
    }
}

#[cfg(not(windows))]
pub fn fetch_latest_release() -> Result<ReleaseInfo, String> {
    Err("Unsupported platform".to_string())
}

/// Opens a verified GitHub Releases URL in the user's default browser without flashing a console window.
#[cfg(windows)]
pub fn open_release_url(url: &str) {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let safe_url = if url.starts_with("https://github.com/CG-Bai/FXSearch-AE") {
        url
    } else {
        GITHUB_RELEASES_URL
    };
    let op_w = to_wide("open");
    let url_w = to_wide(safe_url);
    unsafe {
        let _ = ShellExecuteW(
            null_mut(),
            op_w.as_ptr(),
            url_w.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        );
    }
}

#[cfg(not(windows))]
pub fn open_release_url(_url: &str) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_semver_comparison_and_tag_parsing() {
        assert_eq!(parse_semver("v1.2.0"), Some((1, 2, 0)));
        assert_eq!(parse_semver("V1.10.3-beta.1"), Some((1, 10, 3)));
        assert_eq!(parse_semver("2.0"), Some((2, 0, 0)));
        assert_eq!(parse_semver("invalid"), None);

        assert!(is_newer_version("v1.2.1", "1.2.0"));
        assert!(is_newer_version("v1.10.0", "1.2.0"));
        assert!(is_newer_version("2.0.0", "1.9.9"));
        assert!(!is_newer_version("v1.2.0", "1.2.0"));
        assert!(!is_newer_version("v1.1.3", "1.2.0"));
    }

    #[test]
    fn test_parse_github_release_json() {
        let sample = r#"{
            "tag_name": "v1.3.0",
            "html_url": "https://github.com/CG-Bai/FXSearch-AE/releases/tag/v1.3.0",
            "name": "FXSearch v1.3.0"
        }"#;
        let info = parse_github_release_json(sample).unwrap();
        assert_eq!(info.latest_version, "1.3.0");
        assert_eq!(
            info.html_url,
            "https://github.com/CG-Bai/FXSearch-AE/releases/tag/v1.3.0"
        );

        // Non-repo URL should fall back safely to official releases URL
        let sample_bad_url = r#"{
            "tag_name": "v1.4.0",
            "html_url": "https://evil.example.com/phish"
        }"#;
        let info2 = parse_github_release_json(sample_bad_url).unwrap();
        assert_eq!(info2.html_url, GITHUB_RELEASES_URL);
    }

    #[test]
    fn test_auto_check_interval_throttling() {
        assert!(!should_auto_check(false, 0, 100_000));
        assert!(should_auto_check(true, 0, 100_000));
        assert!(!should_auto_check(true, 100_000, 100_000 + 3600));
        assert!(should_auto_check(true, 100_000, 100_000 + AUTO_CHECK_INTERVAL_SECS));
    }
}
