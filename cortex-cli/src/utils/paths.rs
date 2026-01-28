//! Path utilities for the Cortex CLI.
//!
//! Provides functions for path manipulation, validation, and security checks.

use std::path::{Path, PathBuf};

/// Get the cortex home directory.
///
/// Uses the following precedence:
/// 1. `CORTEX_HOME` environment variable if set
/// 2. `~/.cortex` as fallback
///
/// # Returns
/// The path to the cortex home directory.
pub fn get_cortex_home() -> PathBuf {
    cortex_common::get_cortex_home().unwrap_or_else(|| {
        dirs::home_dir()
            .map(|h| h.join(".cortex"))
            .unwrap_or_else(|| PathBuf::from(".cortex"))
    })
}

/// Expand tilde (`~`) in a path to the user's home directory.
///
/// # Arguments
/// * `path` - The path string to expand
///
/// # Returns
/// The expanded path, or the original if home directory cannot be determined.
///
/// # Example
/// ```ignore
/// let expanded = expand_tilde("~/documents/file.txt");
/// // Returns: /home/user/documents/file.txt
/// ```
pub fn expand_tilde(path: &str) -> String {
    if path.starts_with("~/") {
        if let Some(home) = dirs::home_dir() {
            return home.join(&path[2..]).to_string_lossy().to_string();
        }
    }
    path.to_string()
}

/// Validate a path for security concerns.
///
/// Checks for:
/// - Path traversal attempts (`..`)
/// - System-critical paths that should not be modified
/// - Device files on Unix systems
///
/// # Arguments
/// * `path` - The path to validate
/// * `base_dir` - Optional base directory for containment check
///
/// # Returns
/// `Ok(())` if the path is safe, or an error message describing the issue.
pub fn validate_path_safety(path: &Path, base_dir: Option<&Path>) -> Result<(), String> {
    let path_str = path.to_string_lossy();

    // Check for path traversal attempts
    if path_str.contains("..") {
        return Err("Path contains traversal sequence '..'".to_string());
    }

    // Check for absolute paths that escape the base directory
    if let Some(base) = base_dir {
        if path.is_absolute() {
            let canonical_path = path.canonicalize().ok();
            let canonical_base = base.canonicalize().ok();

            if let (Some(cp), Some(cb)) = (canonical_path, canonical_base) {
                if !cp.starts_with(&cb) {
                    return Err(format!(
                        "Path '{}' escapes base directory '{}'",
                        path.display(),
                        base.display()
                    ));
                }
            }
        }
    }

    // Block system-critical paths
    let critical_paths = [
        "/etc", "/usr", "/bin", "/sbin", "/lib", "/lib64", "/boot", "/root", "/var/run",
        "/var/lib", "/proc", "/sys", "/dev",
    ];

    for critical in critical_paths {
        if path_str.starts_with(critical) && !path_str.starts_with("/etc/cortex") {
            return Err(format!(
                "Path '{}' is in a protected system directory",
                path.display()
            ));
        }
    }

    Ok(())
}

/// Sensitive system paths that should trigger a security warning when read.
pub const SENSITIVE_PATHS: &[&str] = &[
    "/etc/passwd",
    "/etc/shadow",
    "/etc/group",
    "/etc/gshadow",
    "/etc/sudoers",
    "/etc/ssh/",
    "/etc/ssl/",
    "/etc/pki/",
    "/.ssh/",
    "/.gnupg/",
    "/.aws/",
    "/.azure/",
    "/.gcloud/",
    "/.kube/",
    "/.docker/config.json",
    "/.npmrc",
    "/.pypirc",
    "/.netrc",
    "/.gitconfig",
    "/id_rsa",
    "/id_dsa",
    "/id_ecdsa",
    "/id_ed25519",
    "/.env",
    "/credentials",
    "/secrets",
    "/private",
    "/token",
];

/// Check if a path appears to be a sensitive system file.
///
/// # Arguments
/// * `path` - The path to check
///
/// # Returns
/// `true` if the path appears sensitive, `false` otherwise.
pub fn is_sensitive_path(path: &Path) -> bool {
    let path_str = path.to_string_lossy().to_lowercase();

    for sensitive in SENSITIVE_PATHS {
        if path_str.contains(&sensitive.to_lowercase()) {
            return true;
        }
    }

    // Also check for common sensitive file extensions
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        let ext_lower = ext.to_lowercase();
        if matches!(
            ext_lower.as_str(),
            "pem" | "key" | "crt" | "cer" | "pfx" | "p12"
        ) {
            return true;
        }
    }

    false
}

/// Join path components safely, preventing path traversal.
///
/// # Arguments
/// * `base` - The base directory
/// * `path` - The path to join
///
/// # Returns
/// The joined path if safe, or an error if path traversal was detected.
pub fn safe_join(base: &Path, path: &str) -> Result<PathBuf, String> {
    // First expand tilde
    let expanded = expand_tilde(path);
    let joined = base.join(&expanded);

    // Validate the result
    validate_path_safety(&joined, Some(base))?;

    Ok(joined)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_expand_tilde() {
        // Just test that it doesn't panic on empty or regular paths
        assert_eq!(expand_tilde(""), "");
        assert_eq!(expand_tilde("/absolute/path"), "/absolute/path");
        assert_eq!(expand_tilde("relative/path"), "relative/path");
        // Tilde expansion depends on HOME env var, so we just check it doesn't panic
        let _ = expand_tilde("~/some/path");
    }

    #[test]
    fn test_path_traversal_detection() {
        let path = Path::new("../../../etc/passwd");
        let result = validate_path_safety(path, None);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("traversal"));
    }

    #[test]
    fn test_sensitive_path_detection() {
        assert!(is_sensitive_path(Path::new("/home/user/.ssh/id_rsa")));
        assert!(is_sensitive_path(Path::new("/home/user/.aws/credentials")));
        assert!(is_sensitive_path(Path::new("secret.pem")));
        assert!(!is_sensitive_path(Path::new(
            "/home/user/documents/file.txt"
        )));
    }
}
