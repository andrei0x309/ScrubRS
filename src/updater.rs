use std::ffi::c_void;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Networking::WinHttp::{
    INTERNET_DEFAULT_HTTPS_PORT, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
    WINHTTP_ACCESS_TYPE_NO_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_QUERY_FLAG_NUMBER,
    WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen,
    WinHttpOpenRequest, WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData,
    WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts,
};

use crate::constants::{
    API_HOST, API_LATEST_RELEASE_PATH, CURRENT_VERSION, RAW_CARGO_TOML_PATH, RAW_HOST, RELEASES_URL,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub release_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateStatus {
    Idle,
    Checking,
    UpToDate(UpdateInfo),
    Available(UpdateInfo),
    Error(String),
}

struct HandleGuard(*mut c_void);

impl Drop for HandleGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                WinHttpCloseHandle(self.0);
            }
        }
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn format_winhttp_error(action: &str, err: std::io::Error) -> String {
    match err.raw_os_error() {
        Some(12002) => format!("{action}: connection timed out (check your internet connection)."),
        Some(12007) => format!("{action}: could not resolve GitHub host (DNS lookup failed)."),
        Some(12029) => format!("{action}: could not connect to GitHub."),
        Some(code) => format!("{action}: WinHTTP error {code}."),
        None => format!("{action}: {err}"),
    }
}

fn https_get(host: &str, path: &str, accept: Option<&str>) -> Result<(u32, String), String> {
    match https_get_with_access(host, path, accept, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY) {
        Ok(res) => Ok(res),
        Err(12002) => {
            // Retry directly without proxy auto-discovery in case Windows WPAD stalled
            https_get_with_access(host, path, accept, WINHTTP_ACCESS_TYPE_NO_PROXY)
                .map_err(|code| format_winhttp_error("Network request failed", std::io::Error::from_raw_os_error(code)))
        }
        Err(code) => Err(format_winhttp_error(
            "Network request failed",
            std::io::Error::from_raw_os_error(code),
        )),
    }
}

fn https_get_with_access(
    host: &str,
    path: &str,
    accept: Option<&str>,
    access_type: u32,
) -> Result<(u32, String), i32> {
    let user_agent = to_wide(&format!("ScrubRS/{CURRENT_VERSION}"));
    let session = HandleGuard(unsafe {
        WinHttpOpen(user_agent.as_ptr(), access_type, null(), null(), 0)
    });
    if session.0.is_null() {
        return Err(std::io::Error::last_os_error().raw_os_error().unwrap_or(-1));
    }

    unsafe {
        WinHttpSetTimeouts(session.0, 5000, 5000, 5000, 8000);
    }

    let host_w = to_wide(host);
    let connect = HandleGuard(unsafe {
        WinHttpConnect(session.0, host_w.as_ptr(), INTERNET_DEFAULT_HTTPS_PORT, 0)
    });
    if connect.0.is_null() {
        return Err(std::io::Error::last_os_error().raw_os_error().unwrap_or(-1));
    }

    let method_w = to_wide("GET");
    let path_w = to_wide(path);
    let request = HandleGuard(unsafe {
        WinHttpOpenRequest(
            connect.0,
            method_w.as_ptr(),
            path_w.as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        )
    });
    if request.0.is_null() {
        return Err(std::io::Error::last_os_error().raw_os_error().unwrap_or(-1));
    }

    let headers_w = accept.map(|a| to_wide(&format!("Accept: {a}\r\n")));
    let (headers_ptr, headers_len) = match &headers_w {
        Some(w) => (w.as_ptr(), (w.len() - 1) as u32),
        None => (null(), 0),
    };

    if unsafe { WinHttpSendRequest(request.0, headers_ptr, headers_len, null_mut(), 0, 0, 0) } == 0 {
        return Err(std::io::Error::last_os_error().raw_os_error().unwrap_or(-1));
    }

    if unsafe { WinHttpReceiveResponse(request.0, null_mut()) } == 0 {
        return Err(std::io::Error::last_os_error().raw_os_error().unwrap_or(-1));
    }

    let mut status_code: u32 = 0;
    let mut status_size: u32 = std::mem::size_of::<u32>() as u32;
    if unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&raw mut status_code).cast::<c_void>(),
            &raw mut status_size,
            null_mut(),
        )
    } == 0
    {
        return Err(std::io::Error::last_os_error().raw_os_error().unwrap_or(-1));
    }

    let mut body = Vec::new();
    loop {
        let mut available: u32 = 0;
        if unsafe { WinHttpQueryDataAvailable(request.0, &raw mut available) } == 0 {
            return Err(std::io::Error::last_os_error().raw_os_error().unwrap_or(-1));
        }
        if available == 0 {
            break;
        }

        let mut chunk = vec![0u8; available as usize];
        let mut downloaded: u32 = 0;
        if unsafe {
            WinHttpReadData(
                request.0,
                chunk.as_mut_ptr().cast::<c_void>(),
                available,
                &raw mut downloaded,
            )
        } == 0
        {
            return Err(std::io::Error::last_os_error().raw_os_error().unwrap_or(-1));
        }
        chunk.truncate(downloaded as usize);
        body.extend_from_slice(&chunk);
    }

    Ok((status_code, String::from_utf8_lossy(&body).into_owned()))
}


/// Checks https://github.com/andrei0x309/ScrubRS for the latest version.
/// Tries the GitHub Releases API first, and falls back to `Cargo.toml` on `main`
/// if no GitHub Release is published yet.
pub fn check_for_updates() -> Result<UpdateInfo, String> {
    let (status, body) = https_get(
        API_HOST,
        API_LATEST_RELEASE_PATH,
        Some("application/vnd.github+json"),
    )?;

    if status == 200 {
        if let Some(tag) = extract_json_string(&body, "tag_name") {
            let release_url =
                extract_json_string(&body, "html_url").unwrap_or_else(|| RELEASES_URL.to_owned());
            return build_update_info(&tag, release_url);
        }
        return Err("GitHub release response did not contain a tag_name.".to_owned());
    }

    // 404 means the repository has no published releases yet; fall back to Cargo.toml on main.
    if status == 404 {
        let (raw_status, cargo_toml) = https_get(RAW_HOST, RAW_CARGO_TOML_PATH, None)?;
        if raw_status == 200 {
            let version = extract_cargo_package_version(&cargo_toml)
                .ok_or_else(|| "Could not find package version in remote Cargo.toml.".to_owned())?;
            return build_update_info(&version, RELEASES_URL.to_owned());
        }
        return Err(format!(
            "Failed to fetch Cargo.toml from repository (HTTP {raw_status})."
        ));
    }

    Err(format!("GitHub API returned HTTP {status}."))
}

fn build_update_info(remote_version_raw: &str, release_url: String) -> Result<UpdateInfo, String> {
    let latest_clean = normalize_version(remote_version_raw).to_owned();
    let current = parse_semver(CURRENT_VERSION)
        .ok_or_else(|| format!("Invalid local version: {CURRENT_VERSION}"))?;
    let latest = parse_semver(&latest_clean)
        .ok_or_else(|| format!("Invalid remote version: {remote_version_raw}"))?;

    Ok(UpdateInfo {
        current_version: CURRENT_VERSION.to_owned(),
        latest_version: latest_clean,
        update_available: latest > current,
        release_url,
    })
}

pub fn normalize_version(raw: &str) -> &str {
    raw.trim().trim_start_matches(['v', 'V'])
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct SemVer {
    major: u64,
    minor: u64,
    patch: u64,
    // Stable releases (None) sort higher than pre-releases (Some(...))
    is_stable: bool,
    pre: String,
}

fn parse_semver(raw: &str) -> Option<SemVer> {
    let s = normalize_version(raw);
    let s = s.split('+').next()?.trim();
    let (core, pre) = match s.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (s, None),
    };

    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }

    Some(SemVer {
        major,
        minor,
        patch,
        is_stable: pre.is_none(),
        pre: pre.unwrap_or("").to_owned(),
    })
}

fn extract_json_string(json: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let mut search_from = 0;

    while let Some(rel_idx) = json[search_from..].find(&needle) {
        let key_end = search_from + rel_idx + needle.len();
        let rest = json[key_end..].trim_start();
        if let Some(after_colon) = rest.strip_prefix(':') {
            let after_colon = after_colon.trim_start();
            if let Some(content) = after_colon.strip_prefix('"') {
                let mut out = String::new();
                let mut chars = content.chars();
                while let Some(c) = chars.next() {
                    match c {
                        '\\' => {
                            if let Some(esc) = chars.next() {
                                match esc {
                                    '"' => out.push('"'),
                                    '\\' => out.push('\\'),
                                    '/' => out.push('/'),
                                    'n' => out.push('\n'),
                                    'r' => out.push('\r'),
                                    't' => out.push('\t'),
                                    other => out.push(other),
                                }
                            }
                        }
                        '"' => return Some(out),
                        other => out.push(other),
                    }
                }
            }
        }
        search_from = key_end;
    }

    None
}

fn extract_cargo_package_version(toml: &str) -> Option<String> {
    let mut in_package = false;
    for line in toml.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_package = trimmed == "[package]";
            continue;
        }
        if in_package {
            if let Some(rest) = trimmed.strip_prefix("version") {
                let rest = rest.trim_start();
                if let Some(val) = rest.strip_prefix('=') {
                    let val = val.trim();
                    let val = val.strip_prefix('"')?.split('"').next()?;
                    return Some(val.to_owned());
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_handles_numeric_and_prerelease() {
        assert!(parse_semver("0.2.0") > parse_semver("0.1.0"));
        assert!(parse_semver("v0.10.0") > parse_semver("0.2.0"));
        assert!(parse_semver("1.0.0") > parse_semver("1.0.0-rc.1"));
        assert_eq!(parse_semver("v0.1.0"), parse_semver("0.1.0"));
        assert!(parse_semver("invalid").is_none());
    }

    #[test]
    fn json_string_extraction_works() {
        let sample = r#"{
            "url": "https://api.github.com/repos/andrei0x309/ScrubRS/releases/1",
            "tag_name": "v0.2.1",
            "html_url": "https://github.com/andrei0x309/ScrubRS/releases/tag/v0.2.1"
        }"#;
        assert_eq!(
            extract_json_string(sample, "tag_name").as_deref(),
            Some("v0.2.1")
        );
        assert_eq!(
            extract_json_string(sample, "html_url").as_deref(),
            Some("https://github.com/andrei0x309/ScrubRS/releases/tag/v0.2.1")
        );
    }

    #[test]
    fn cargo_toml_version_extraction_works() {
        let toml = r#"
[package]
name = "ScrubRS"
version = "0.3.0"
edition = "2024"

[dependencies]
dirs = "7.0.0"
"#;
        assert_eq!(
            extract_cargo_package_version(toml).as_deref(),
            Some("0.3.0")
        );
    }
}
