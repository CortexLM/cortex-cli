//! WSL (Windows Subsystem for Linux) path handling.
//!
//! Utilities for converting between Windows and WSL paths.

use std::ffi::OsStr;

/// Check if running under WSL.
pub fn is_wsl() -> bool {
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("WSL_DISTRO_NAME").is_some() {
            return true;
        }
        match std::fs::read_to_string("/proc/version") {
            Ok(version) => version.to_lowercase().contains("microsoft"),
            Err(_) => false,
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

/// Convert a Windows absolute path to a WSL mount path.
///
/// Converts paths like `C:\foo\bar` or `C:/foo/bar` to `/mnt/c/foo/bar`.
/// Returns `None` if the input doesn't look like a Windows drive path.
pub fn win_path_to_wsl(path: &str) -> Option<String> {
    let bytes = path.as_bytes();
    if bytes.len() < 3
        || bytes[1] != b':'
        || !(bytes[2] == b'\\' || bytes[2] == b'/')
        || !bytes[0].is_ascii_alphabetic()
    {
        return None;
    }
    let drive = (bytes[0] as char).to_ascii_lowercase();
    let tail = path[3..].replace('\\', "/");
    if tail.is_empty() {
        return Some(format!("/mnt/{drive}"));
    }
    Some(format!("/mnt/{drive}/{tail}"))
}

/// Convert a WSL mount path to a Windows path.
///
/// Converts paths like `/mnt/c/foo/bar` to `C:/foo/bar`.
/// Returns `None` if the input doesn't look like a WSL mount path.
pub fn wsl_path_to_win(path: &str) -> Option<String> {
    if !path.starts_with("/mnt/") {
        return None;
    }

    let rest = &path[5..];
    if rest.is_empty() {
        return None;
    }

    let bytes = rest.as_bytes();
    if !bytes[0].is_ascii_alphabetic() {
        return None;
    }

    let drive = (bytes[0] as char).to_ascii_uppercase();

    if rest.len() == 1 {
        return Some(format!("{drive}:/"));
    }

    if bytes[1] != b'/' {
        return None;
    }

    let tail = &rest[2..];
    Some(format!("{drive}:/{tail}"))
}

/// If under WSL and given a Windows-style path, return the equivalent WSL path.
/// Otherwise returns the input unchanged.
pub fn normalize_for_wsl<P: AsRef<OsStr>>(path: P) -> String {
    let value = path.as_ref().to_string_lossy().to_string();
    if !is_wsl() {
        return value;
    }
    if let Some(mapped) = win_path_to_wsl(&value) {
        return mapped;
    }
    value
}

/// If under WSL and given a WSL mount path, return the equivalent Windows path.
/// Otherwise returns the input unchanged.
pub fn normalize_for_windows<P: AsRef<OsStr>>(path: P) -> String {
    let value = path.as_ref().to_string_lossy().to_string();
    if !is_wsl() {
        return value;
    }
    if let Some(mapped) = wsl_path_to_win(&value) {
        return mapped;
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn win_to_wsl_basic() {
        assert_eq!(
            win_path_to_wsl(r"C:\Temp\file.zip").as_deref(),
            Some("/mnt/c/Temp/file.zip")
        );
        assert_eq!(
            win_path_to_wsl("D:/Work/file.tgz").as_deref(),
            Some("/mnt/d/Work/file.tgz")
        );
        assert!(win_path_to_wsl("/home/user/file").is_none());
    }

    #[test]
    fn wsl_to_win_basic() {
        assert_eq!(
            wsl_path_to_win("/mnt/c/Temp/file.zip").as_deref(),
            Some("C:/Temp/file.zip")
        );
        assert_eq!(
            wsl_path_to_win("/mnt/d/Work/file.tgz").as_deref(),
            Some("D:/Work/file.tgz")
        );
        assert!(wsl_path_to_win("/home/user/file").is_none());
    }

    #[test]
    fn normalize_is_noop_on_unix_paths() {
        assert_eq!(normalize_for_wsl("/home/u/x"), "/home/u/x");
    }

    #[test]
    fn drive_root_paths() {
        // win_path_to_wsl returns without trailing slash for root paths
        assert_eq!(win_path_to_wsl("C:/").as_deref(), Some("/mnt/c"));
        assert_eq!(wsl_path_to_win("/mnt/c").as_deref(), Some("C:/"));
    }
}
