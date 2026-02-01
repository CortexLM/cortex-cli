//! Shared utility functions for debug commands.

use anyhow::Result;
use std::path::PathBuf;

// =============================================================================
// Path utilities
// =============================================================================

/// Get the cortex home directory.
pub fn get_cortex_home() -> PathBuf {
    dirs::home_dir()
        .map(|h| h.join(".cortex"))
        .unwrap_or_else(|| PathBuf::from(".cortex"))
}

/// Get the cortex home directory (alternative function name for clarity).
pub fn get_cortex_home_or_default() -> PathBuf {
    dirs::home_dir()
        .map(|h| h.join(".cortex"))
        .unwrap_or_else(|| PathBuf::from(".cortex"))
}

/// Calculate directory size.
pub fn dir_size(path: &PathBuf) -> Result<u64> {
    let mut total = 0;
    if path.is_dir() {
        for entry in std::fs::read_dir(path)? {
            let entry = entry?;
            let meta = entry.metadata()?;
            if meta.is_dir() {
                total += dir_size(&entry.path())?;
            } else {
                total += meta.len();
            }
        }
    }
    Ok(total)
}

/// Get the directories in the PATH environment variable.
pub fn get_path_directories() -> Vec<PathBuf> {
    std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).collect())
        .unwrap_or_default()
}

// =============================================================================
// Formatting utilities
// =============================================================================

/// Format file size in human-readable format.
pub fn format_size(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;

    if bytes >= GB {
        format!("{:.2} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.2} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.2} KB", bytes as f64 / KB as f64)
    } else {
        format!("{} B", bytes)
    }
}

// =============================================================================
// Sensitive data handling
// =============================================================================

/// Patterns that indicate a variable contains sensitive data.
const SENSITIVE_PATTERNS: &[&str] = &[
    "API_KEY",
    "SECRET",
    "TOKEN",
    "PASSWORD",
    "CREDENTIAL",
    "PRIVATE",
    "AUTH",
    "ACCESS_KEY",
    "BEARER",
    "SESSION",
];

/// Check if an environment variable name indicates sensitive data.
pub fn is_sensitive_var_name(name: &str) -> bool {
    let name_upper = name.to_uppercase();
    SENSITIVE_PATTERNS
        .iter()
        .any(|pattern| name_upper.contains(pattern))
}

/// Redact a sensitive value, showing only first and last few characters.
pub fn redact_sensitive_value(value: &str) -> String {
    if value.is_empty() {
        return "[EMPTY]".to_string();
    }
    if value.len() <= 8 {
        return "[REDACTED]".to_string();
    }
    // Show first 4 and last 4 characters
    format!("{}...{}", &value[..4], &value[value.len() - 4..])
}

// =============================================================================
// Command checking
// =============================================================================

/// Check if a command is installed and get its path/version.
pub async fn check_command_installed(command: &str) -> (bool, Option<PathBuf>, Option<String>) {
    #[cfg(windows)]
    let which_cmd = "where";
    #[cfg(not(windows))]
    let which_cmd = "which";

    let output = tokio::process::Command::new(which_cmd)
        .arg(command)
        .output()
        .await;

    match output {
        Ok(out) if out.status.success() => {
            let path_str = String::from_utf8_lossy(&out.stdout);
            let path = path_str.lines().next().map(|s| PathBuf::from(s.trim()));

            // Try to get version
            let version = tokio::process::Command::new(command)
                .arg("--version")
                .output()
                .await
                .ok()
                .and_then(|v| {
                    if v.status.success() {
                        let ver = String::from_utf8_lossy(&v.stdout);
                        ver.lines().next().map(|s| s.trim().to_string())
                    } else {
                        None
                    }
                });

            (true, path, version)
        }
        _ => (false, None, None),
    }
}

// =============================================================================
// MIME type detection
// =============================================================================

/// Guess MIME type from file extension.
pub fn guess_mime_type(ext: &str) -> String {
    match ext.to_lowercase().as_str() {
        // Text
        "txt" => "text/plain",
        "md" | "markdown" => "text/markdown",
        "html" | "htm" => "text/html",
        "css" => "text/css",
        "csv" => "text/csv",
        "xml" => "text/xml",
        // Code
        "rs" => "text/x-rust",
        "js" => "text/javascript",
        "ts" => "text/typescript",
        "jsx" => "text/jsx",
        "tsx" => "text/tsx",
        "py" => "text/x-python",
        "rb" => "text/x-ruby",
        "go" => "text/x-go",
        "java" => "text/x-java",
        "c" | "h" => "text/x-c",
        "cpp" | "hpp" | "cc" => "text/x-c++",
        "cs" => "text/x-csharp",
        "swift" => "text/x-swift",
        "kt" => "text/x-kotlin",
        "sh" | "bash" => "text/x-shellscript",
        "ps1" => "text/x-powershell",
        "sql" => "text/x-sql",
        // Config
        "json" => "application/json",
        "yaml" | "yml" => "text/yaml",
        "toml" => "text/toml",
        "ini" | "cfg" => "text/plain",
        // Images
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        // Documents
        "pdf" => "application/pdf",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        // Archives
        "zip" => "application/zip",
        "tar" => "application/x-tar",
        "gz" => "application/gzip",
        // Executables
        "exe" => "application/x-msdownload",
        "dll" => "application/x-msdownload",
        "so" => "application/x-sharedlib",
        "dylib" => "application/x-mach-binary",
        // Default
        _ => "application/octet-stream",
    }
    .to_string()
}

// =============================================================================
// File system utilities
// =============================================================================

/// Check if the current user can write to the file.
///
/// This function attempts to open the file for writing to determine
/// if the current user has write access. This is more accurate than
/// checking permission bits, as it accounts for ownership, group
/// membership, and ACLs.
pub fn is_writable_by_current_user(path: &std::path::Path) -> bool {
    std::fs::OpenOptions::new().write(true).open(path).is_ok()
}

/// Get Unix permission mode and format as string (e.g., "rw-r--r--").
/// Returns (permission_string, numeric_mode) tuple.
#[cfg(unix)]
pub fn get_unix_permissions(meta: &std::fs::Metadata) -> (Option<String>, Option<u32>) {
    use std::os::unix::fs::PermissionsExt;
    let mode = meta.permissions().mode();
    // Extract just the permission bits (last 9 bits)
    let perm_bits = mode & 0o777;

    let permission_string = format!(
        "{}{}{}{}{}{}{}{}{}",
        if perm_bits & 0o400 != 0 { 'r' } else { '-' },
        if perm_bits & 0o200 != 0 { 'w' } else { '-' },
        if perm_bits & 0o100 != 0 { 'x' } else { '-' },
        if perm_bits & 0o040 != 0 { 'r' } else { '-' },
        if perm_bits & 0o020 != 0 { 'w' } else { '-' },
        if perm_bits & 0o010 != 0 { 'x' } else { '-' },
        if perm_bits & 0o004 != 0 { 'r' } else { '-' },
        if perm_bits & 0o002 != 0 { 'w' } else { '-' },
        if perm_bits & 0o001 != 0 { 'x' } else { '-' },
    );

    (Some(permission_string), Some(perm_bits))
}

/// Get Unix permission mode and format as string.
/// On non-Unix systems, returns None.
#[cfg(not(unix))]
pub fn get_unix_permissions(_meta: &std::fs::Metadata) -> (Option<String>, Option<u32>) {
    (None, None)
}

/// Detect special file types (FIFO, socket, block device, char device).
/// Uses stat() to determine the file type WITHOUT opening/reading the file,
/// which would block indefinitely for FIFOs and sockets.
pub fn detect_special_file_type(path: &std::path::Path) -> Option<String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::FileTypeExt;
        if let Ok(meta) = std::fs::metadata(path) {
            let file_type = meta.file_type();
            if file_type.is_fifo() {
                return Some("fifo".to_string());
            }
            if file_type.is_socket() {
                return Some("socket".to_string());
            }
            if file_type.is_block_device() {
                return Some("block_device".to_string());
            }
            if file_type.is_char_device() {
                return Some("char_device".to_string());
            }
        }
        None
    }

    #[cfg(not(unix))]
    {
        // On non-Unix systems, special file types are not common
        let _ = path;
        None
    }
}

/// Check if the path is on a virtual filesystem like procfs or sysfs.
/// These filesystems report size=0 in stat() for files that have actual content. (#2829)
#[cfg(target_os = "linux")]
pub fn is_virtual_filesystem(path: &std::path::Path) -> bool {
    let path_str = path.to_string_lossy();
    path_str.starts_with("/proc/")
        || path_str.starts_with("/sys/")
        || path_str.starts_with("/dev/")
        || path_str == "/proc"
        || path_str == "/sys"
        || path_str == "/dev"
}

/// Check if the path is on a virtual filesystem like procfs or sysfs.
/// On non-Linux systems, return false as these filesystems are Linux-specific.
#[cfg(not(target_os = "linux"))]
pub fn is_virtual_filesystem(_path: &std::path::Path) -> bool {
    false
}

/// Detect encoding and binary status.
pub fn detect_encoding_and_binary(path: &PathBuf) -> (Option<String>, Option<bool>) {
    // Read first 8KB to check for binary content
    let Ok(file) = std::fs::File::open(path) else {
        return (None, None);
    };

    use std::io::Read;
    let mut reader = std::io::BufReader::new(file);
    let mut buffer = [0u8; 8192];
    let Ok(bytes_read) = reader.read(&mut buffer) else {
        return (None, None);
    };

    let sample = &buffer[..bytes_read];

    // Check for null bytes (common in binary files)
    let has_null = sample.contains(&0);

    // Check for UTF-8 BOM
    let has_utf8_bom = sample.starts_with(&[0xEF, 0xBB, 0xBF]);

    // Check for UTF-16 BOM
    let has_utf16_le_bom = sample.starts_with(&[0xFF, 0xFE]);
    let has_utf16_be_bom = sample.starts_with(&[0xFE, 0xFF]);

    let encoding = if has_utf8_bom {
        Some("UTF-8 (with BOM)".to_string())
    } else if has_utf16_le_bom {
        Some("UTF-16 LE".to_string())
    } else if has_utf16_be_bom {
        Some("UTF-16 BE".to_string())
    } else if !has_null && std::str::from_utf8(sample).is_ok() {
        Some("UTF-8".to_string())
    } else if has_null {
        Some("Binary".to_string())
    } else {
        Some("Unknown".to_string())
    };

    let is_binary = Some(has_null);

    (encoding, is_binary)
}

// =============================================================================
// System information utilities
// =============================================================================

/// Get OS version using platform-specific commands.
pub async fn get_os_version() -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        // Try to get Windows version
        let output = tokio::process::Command::new("cmd")
            .args(["/c", "ver"])
            .output()
            .await
            .ok()?;
        if output.status.success() {
            let ver = String::from_utf8_lossy(&output.stdout);
            return Some(ver.trim().to_string());
        }
        None
    }

    #[cfg(target_os = "macos")]
    {
        // Try to get macOS version
        let output = tokio::process::Command::new("sw_vers")
            .arg("-productVersion")
            .output()
            .await
            .ok()?;
        if output.status.success() {
            let ver = String::from_utf8_lossy(&output.stdout);
            return Some(ver.trim().to_string());
        }
        None
    }

    #[cfg(target_os = "linux")]
    {
        // Try to read /etc/os-release
        if let Ok(content) = std::fs::read_to_string("/etc/os-release") {
            for line in content.lines() {
                if line.starts_with("PRETTY_NAME=") {
                    let name = line
                        .trim_start_matches("PRETTY_NAME=")
                        .trim_matches('"')
                        .to_string();
                    return Some(name);
                }
            }
        }
        // Fallback to uname
        let output = tokio::process::Command::new("uname")
            .arg("-r")
            .output()
            .await
            .ok()?;
        if output.status.success() {
            let ver = String::from_utf8_lossy(&output.stdout);
            return Some(ver.trim().to_string());
        }
        None
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        None
    }
}

/// Get Rust version if rustc is available.
pub async fn get_rust_version() -> Option<String> {
    let output = tokio::process::Command::new("rustc")
        .arg("--version")
        .output()
        .await
        .ok()?;
    if output.status.success() {
        let ver = String::from_utf8_lossy(&output.stdout);
        return Some(ver.trim().to_string());
    }
    None
}

/// Get user information, handling container environments where UID may not be in /etc/passwd.
///
/// Returns (username, uid) where username falls back to "uid:<number>" if not found.
pub fn get_user_info() -> (Option<String>, Option<u32>) {
    // Try to get username from environment first
    let env_user = std::env::var("USER")
        .ok()
        .or_else(|| std::env::var("USERNAME").ok());

    #[cfg(unix)]
    {
        let uid = unsafe { libc::getuid() };

        // If we got a username from env, use it
        if let Some(user) = env_user {
            return (Some(user), Some(uid));
        }

        // Fallback: use UID string (common in containers with arbitrary UIDs)
        (Some(format!("uid:{}", uid)), Some(uid))
    }

    #[cfg(not(unix))]
    {
        (env_user, None)
    }
}

/// Get available memory, considering container cgroup limits on Linux.
///
/// Returns (memory_bytes, is_container_limited).
pub fn get_available_memory() -> (Option<u64>, Option<bool>) {
    #[cfg(target_os = "linux")]
    {
        // Try cgroup v2 first (unified hierarchy)
        if let Ok(limit) = std::fs::read_to_string("/sys/fs/cgroup/memory.max") {
            let limit = limit.trim();
            if limit != "max"
                && let Ok(bytes) = limit.parse::<u64>()
            {
                return (Some(bytes), Some(true));
            }
        }

        // Try cgroup v1
        if let Ok(limit) = std::fs::read_to_string("/sys/fs/cgroup/memory/memory.limit_in_bytes") {
            let limit = limit.trim();
            // Check if it's not the max value (which means unlimited)
            if let Ok(bytes) = limit.parse::<u64>() {
                // 9223372036854771712 is typically "unlimited" in cgroup v1
                if bytes < 9223372036854771712 {
                    return (Some(bytes), Some(true));
                }
            }
        }

        // Fall back to /proc/meminfo for host memory
        if let Ok(meminfo) = std::fs::read_to_string("/proc/meminfo") {
            for line in meminfo.lines() {
                if line.starts_with("MemTotal:") {
                    let parts: Vec<&str> = line.split_whitespace().collect();
                    if parts.len() >= 2
                        && let Ok(kb) = parts[1].parse::<u64>()
                    {
                        return (Some(kb * 1024), Some(false));
                    }
                }
            }
        }

        (None, None)
    }

    #[cfg(target_os = "macos")]
    {
        // Use sysctl on macOS
        let output = std::process::Command::new("sysctl")
            .args(["-n", "hw.memsize"])
            .output()
            .ok();

        if let Some(output) = output {
            if output.status.success() {
                let mem_str = String::from_utf8_lossy(&output.stdout);
                if let Ok(bytes) = mem_str.trim().parse::<u64>() {
                    return (Some(bytes), Some(false));
                }
            }
        }

        (None, None)
    }

    #[cfg(target_os = "windows")]
    {
        // On Windows, we could use GlobalMemoryStatusEx but it requires windows-sys crate
        // For now, return None
        (None, None)
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        (None, None)
    }
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_guess_mime_type() {
        assert_eq!(guess_mime_type("rs"), "text/x-rust");
        assert_eq!(guess_mime_type("json"), "application/json");
        assert_eq!(guess_mime_type("png"), "image/png");
        assert_eq!(guess_mime_type("unknown"), "application/octet-stream");
    }

    #[test]
    fn test_format_size() {
        assert_eq!(format_size(500), "500 B");
        assert_eq!(format_size(1024), "1.00 KB");
        assert_eq!(format_size(1048576), "1.00 MB");
        assert_eq!(format_size(1073741824), "1.00 GB");
    }

    #[test]
    fn test_is_sensitive_var_name() {
        // Should match sensitive patterns
        assert!(is_sensitive_var_name("OPENAI_API_KEY"));
        assert!(is_sensitive_var_name("DATABASE_PASSWORD"));
        assert!(is_sensitive_var_name("AWS_SECRET_ACCESS_KEY"));
        assert!(is_sensitive_var_name("AUTH_TOKEN"));
        assert!(is_sensitive_var_name("GITHUB_TOKEN"));
        assert!(is_sensitive_var_name("PRIVATE_KEY"));
        assert!(is_sensitive_var_name("CREDENTIAL_FILE"));
        assert!(is_sensitive_var_name("BEARER_TOKEN"));

        // Should not match non-sensitive patterns
        assert!(!is_sensitive_var_name("PATH"));
        assert!(!is_sensitive_var_name("HOME"));
        assert!(!is_sensitive_var_name("USER"));
        assert!(!is_sensitive_var_name("EDITOR"));
        assert!(!is_sensitive_var_name("SHELL"));
    }

    #[test]
    fn test_redact_sensitive_value() {
        // Empty value
        assert_eq!(redact_sensitive_value(""), "[EMPTY]");

        // Short value (8 or fewer chars)
        assert_eq!(redact_sensitive_value("short"), "[REDACTED]");
        assert_eq!(redact_sensitive_value("12345678"), "[REDACTED]");

        // Longer value shows first/last 4 chars
        // "sk-abc123xyz789" has 15 chars: first 4 = "sk-a", last 4 = "z789"
        assert_eq!(redact_sensitive_value("sk-abc123xyz789"), "sk-a...z789");
        assert_eq!(redact_sensitive_value("supersecretpassword"), "supe...word");
    }
}
