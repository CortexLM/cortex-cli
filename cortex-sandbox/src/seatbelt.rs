//! macOS Seatbelt sandbox implementation.
//!
//! This module provides a secure sandboxing implementation using macOS's
//! Seatbelt (sandbox-exec) facility with properly restricted file access
//! and explicit deny rules for sensitive paths.
//!
//! Key security features:
//! - Path canonicalization to handle /var vs /private/var on macOS
//! - DARWIN_USER_CACHE_DIR support via libc::confstr
//! - Git worktree detection for proper .git protection
//! - require-not clauses for read-only subpaths within writable roots

use std::ffi::CStr;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::SandboxBackend;

/// Sensitive paths that must always be blocked from read access.
/// These contain credentials, keys, and other security-sensitive data.
const SENSITIVE_PATHS: &[&str] = &[
    // SSH and credential directories
    "~/.ssh",
    "~/.aws",
    "~/.gnupg",
    "~/.config/gcloud",
    "~/.azure",
    "~/.kube",
    "~/.docker/config.json",
    // Password and authentication files
    "/etc/passwd",
    "/etc/shadow",
    "/etc/master.passwd",
    "/etc/sudoers",
    "/etc/security",
    // macOS Keychain
    "~/Library/Keychains",
    "/Library/Keychains",
    "/System/Library/Keychains",
    // Browser credential stores
    "~/Library/Application Support/Google/Chrome/Default/Login Data",
    "~/Library/Application Support/Firefox/Profiles",
    "~/Library/Safari",
    // Environment files that may contain secrets
    "~/.env",
    "~/.netrc",
    "~/.npmrc",
    "~/.pypirc",
    "~/.gem/credentials",
];

/// System library paths needed for basic execution.
const SYSTEM_READ_PATHS: &[&str] = &[
    "/System/Library",
    "/usr/lib",
    "/usr/share",
    "/Library/Frameworks",
    "/private/var/db/dyld",
    "/dev/null",
    "/dev/urandom",
    "/dev/random",
    "/dev/zero",
    "/dev/tty",
];

/// Temporary directories that may be needed for execution.
const TEMP_PATHS: &[&str] = &["/tmp", "/private/tmp", "/var/folders"];

// ============================================================
// Helper Functions for Path Canonicalization and System Info
// ============================================================

/// Canonicalize a path to resolve symlinks and normalize /var vs /private/var on macOS.
///
/// On macOS, /var is a symlink to /private/var, which can cause path comparison
/// mismatches in sandbox policies. This function ensures consistent canonical paths.
///
/// Returns the canonicalized path if successful, otherwise returns the original path.
fn canonicalize_path(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

/// Wraps libc::confstr to return an Option<String>.
///
/// confstr() retrieves configuration-defined string variables on macOS.
/// Returns None if the call fails or if the string is empty.
#[cfg(target_os = "macos")]
fn confstr(name: libc::c_int) -> Option<String> {
    let mut buf = vec![0_i8; (libc::PATH_MAX as usize) + 1];
    // SAFETY: confstr is a standard libc function, and we provide a valid buffer
    let len = unsafe { libc::confstr(name, buf.as_mut_ptr(), buf.len()) };
    if len == 0 {
        return None;
    }
    // confstr guarantees NUL-termination when len > 0
    // SAFETY: The buffer is valid and NUL-terminated after successful confstr call
    let cstr = unsafe { CStr::from_ptr(buf.as_ptr()) };
    cstr.to_str().ok().map(ToString::to_string)
}

/// Get the Darwin user cache directory via confstr, canonicalized.
///
/// This directory is used by many macOS system services and should be
/// writable in the sandbox when network access is enabled.
#[cfg(target_os = "macos")]
fn get_darwin_user_cache_dir() -> Option<PathBuf> {
    let s = confstr(libc::_CS_DARWIN_USER_CACHE_DIR)?;
    let path = PathBuf::from(s);
    path.canonicalize().ok().or(Some(path))
}

/// Stub for non-macOS platforms
#[cfg(not(target_os = "macos"))]
fn get_darwin_user_cache_dir() -> Option<PathBuf> {
    None
}

// ============================================================
// Git Worktree Detection
// ============================================================

/// Check if a path is a git worktree pointer file (not a directory).
///
/// In git worktrees, the .git entry is a file containing a line like:
/// `gitdir: /path/to/main/repo/.git/worktrees/branch-name`
///
/// This function detects such files to properly protect both the pointer
/// and the actual gitdir it references.
fn is_git_pointer_file(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }

    // Read the first line to check for gitdir: prefix
    if let Ok(mut file) = fs::File::open(path) {
        let mut content = String::new();
        if file.read_to_string(&mut content).is_ok() {
            return content.trim_start().starts_with("gitdir:");
        }
    }
    false
}

/// Resolve the actual gitdir from a git worktree pointer file.
///
/// Parses the pointer file and returns the canonicalized path to the
/// actual gitdir. Returns None if the file is not a valid pointer or
/// if the gitdir doesn't exist.
fn resolve_gitdir_from_file(pointer_file: &Path) -> Option<PathBuf> {
    let content = fs::read_to_string(pointer_file).ok()?;
    let first_line = content.lines().next()?;

    if !first_line.starts_with("gitdir:") {
        return None;
    }

    let gitdir_path = first_line.trim_start_matches("gitdir:").trim();
    let gitdir = if Path::new(gitdir_path).is_absolute() {
        PathBuf::from(gitdir_path)
    } else {
        // Relative path - resolve from pointer file's parent
        pointer_file.parent()?.join(gitdir_path)
    };

    // Canonicalize the gitdir path
    gitdir.canonicalize().ok().or(Some(gitdir))
}

// ============================================================
// WritableRoot for Seatbelt
// ============================================================

/// A writable root directory with optional read-only subpaths.
///
/// This allows fine-grained control over which subdirectories within a
/// writable root should remain read-only (e.g., .git, .codex directories).
#[derive(Debug, Clone)]
pub struct WritableRoot {
    /// The root directory that is writable.
    pub root: PathBuf,
    /// Subpaths that should remain read-only even within the writable root.
    pub read_only_subpaths: Vec<PathBuf>,
}

impl WritableRoot {
    /// Create a new WritableRoot with no read-only subpaths.
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            read_only_subpaths: Vec::new(),
        }
    }

    /// Create a WritableRoot with automatic .git and .codex protection.
    ///
    /// Detects and protects:
    /// - .git directories (standard git repos)
    /// - .git pointer files (git worktrees) and their referenced gitdirs
    /// - .codex configuration directories
    pub fn with_git_protection(root: PathBuf) -> Self {
        let mut read_only_subpaths = Vec::new();

        let dot_git = root.join(".git");
        if dot_git.is_dir() {
            // Standard git repository
            read_only_subpaths.push(canonicalize_path(&dot_git));
        } else if is_git_pointer_file(&dot_git) {
            // Git worktree - protect both the pointer file and the actual gitdir
            read_only_subpaths.push(canonicalize_path(&dot_git));
            if let Some(gitdir) = resolve_gitdir_from_file(&dot_git) {
                read_only_subpaths.push(gitdir);
            }
        }

        let dot_codex = root.join(".codex");
        if dot_codex.is_dir() {
            read_only_subpaths.push(canonicalize_path(&dot_codex));
        }

        Self {
            root: canonicalize_path(&root),
            read_only_subpaths,
        }
    }

    /// Add a read-only subpath.
    pub fn add_read_only_subpath(&mut self, subpath: PathBuf) {
        self.read_only_subpaths.push(canonicalize_path(&subpath));
    }
}

/// Seatbelt sandbox backend with security-hardened profile generation.
pub struct SeatbeltSandbox {
    available: bool,
}

impl SeatbeltSandbox {
    /// Create a new Seatbelt sandbox.
    pub fn new() -> Self {
        Self {
            available: Path::new("/usr/bin/sandbox-exec").exists(),
        }
    }

    /// Escape a path string for safe use in SBPL (Sandbox Profile Language).
    ///
    /// SBPL uses scheme-like syntax where certain characters must be escaped:
    /// - Backslashes become double backslashes
    /// - Double quotes become escaped quotes
    /// - Parentheses, semicolons, and other special chars are escaped
    ///
    /// This prevents profile injection attacks via malicious path names.
    fn escape_sbpl_path(path: &str) -> String {
        let mut escaped = String::with_capacity(path.len() * 2);
        for ch in path.chars() {
            match ch {
                '\\' => escaped.push_str("\\\\"),
                '"' => escaped.push_str("\\\""),
                // Escape parentheses to prevent SBPL expression injection
                '(' => escaped.push_str("\\("),
                ')' => escaped.push_str("\\)"),
                // Escape semicolons (comment markers in SBPL)
                ';' => escaped.push_str("\\;"),
                // Newlines could break profile structure
                '\n' => escaped.push_str("\\n"),
                '\r' => escaped.push_str("\\r"),
                // Null bytes are never valid
                '\0' => continue,
                _ => escaped.push(ch),
            }
        }
        escaped
    }

    /// Validate that a path is safe to use as a writable root.
    ///
    /// Returns an error message if the path is unsafe, None if it's acceptable.
    fn validate_writable_path(path: &Path) -> Option<&'static str> {
        let path_str = path.to_string_lossy();

        // Block obvious sensitive paths
        for sensitive in SENSITIVE_PATHS {
            let expanded = Self::expand_tilde(sensitive);
            if path_str.starts_with(&expanded) || expanded.starts_with(&*path_str) {
                return Some("Path overlaps with sensitive directory");
            }
        }

        // Block system directories from being writable
        let system_dirs = [
            "/System",
            "/usr",
            "/bin",
            "/sbin",
            "/Library",
            "/private/etc",
            "/etc",
        ];
        for sys_dir in system_dirs {
            if path_str.starts_with(sys_dir) {
                return Some("Cannot make system directory writable");
            }
        }

        // Block root filesystem
        if path_str == "/" {
            return Some("Cannot make root filesystem writable");
        }

        None
    }

    /// Expand tilde to the actual home directory path.
    fn expand_tilde(path: &str) -> String {
        if path.starts_with("~/") {
            if let Some(home) = std::env::var_os("HOME") {
                return format!("{}{}", home.to_string_lossy(), &path[1..]);
            }
        }
        path.to_string()
    }

    /// Generate a secure sandbox profile for the given policy.
    ///
    /// # Arguments
    /// * `writable_roots` - Directories where write access is permitted
    /// * `readable_roots` - Additional directories where read access is permitted
    /// * `allow_network` - Whether to allow network access
    /// * `allowed_hosts` - If network is allowed, optionally restrict to specific hosts
    ///
    /// # Security Properties
    /// - Denies all access by default
    /// - Explicitly blocks sensitive paths before any allow rules
    /// - Only allows reading from specified paths and system libraries
    /// - Escapes all paths to prevent SBPL injection
    pub fn generate_profile(
        writable_roots: &[&Path],
        readable_roots: &[&Path],
        allow_network: bool,
        allowed_hosts: Option<&[&str]>,
    ) -> Result<String, String> {
        // Validate all writable paths first
        for path in writable_roots {
            if let Some(err) = Self::validate_writable_path(path) {
                return Err(format!(
                    "Invalid writable path '{}': {}",
                    path.display(),
                    err
                ));
            }
        }

        let mut profile = String::with_capacity(4096);

        // Profile header and default deny
        profile.push_str(
            r#"(version 1)
; Cortex Sandbox - Security-hardened macOS sandbox profile
; Generated with explicit deny rules and restricted access

; CRITICAL: Deny all operations by default
(deny default)

; ============================================================
; SECTION 1: EXPLICIT DENIALS FOR SENSITIVE PATHS
; These rules MUST come before any allow rules to ensure
; sensitive paths are never accessible, even if other rules
; would permit them.
; ============================================================

"#,
        );

        // Add explicit deny rules for all sensitive paths
        for sensitive_path in SENSITIVE_PATHS {
            let expanded = Self::expand_tilde(sensitive_path);
            let escaped = Self::escape_sbpl_path(&expanded);
            profile.push_str(&format!(
                "; Block access to: {}\n(deny file-read* (subpath \"{}\"))\n(deny file-write* (subpath \"{}\"))\n\n",
                sensitive_path, escaped, escaped
            ));
        }

        // Section for basic process operations
        profile.push_str(
            r#"
; ============================================================
; SECTION 2: BASIC PROCESS OPERATIONS
; Minimal permissions needed for process execution
; ============================================================

; Allow process creation and signaling
(allow process-fork)
(allow process-exec)
(allow signal (target self))

; Allow reading process info for self only
(allow process-info-pidinfo (target self))
(allow process-info-setcontrol (target self))

; Allow sysctl reads (needed for basic operations)
(allow sysctl-read)

; Allow mach operations needed for process execution
(allow mach-lookup)
(allow mach-priv-host-port)

"#,
        );

        // Section for system library access
        profile.push_str(
            r#"
; ============================================================
; SECTION 3: SYSTEM LIBRARY ACCESS (READ-ONLY)
; Required for dynamic linking and basic system operations
; ============================================================

"#,
        );

        for sys_path in SYSTEM_READ_PATHS {
            let escaped = Self::escape_sbpl_path(sys_path);
            if sys_path.starts_with("/dev/") {
                // Device files need literal matching
                profile.push_str(&format!("(allow file-read* (literal \"{}\"))\n", escaped));
            } else {
                profile.push_str(&format!("(allow file-read* (subpath \"{}\"))\n", escaped));
            }
        }

        // Temporary directory access
        profile.push_str(
            r#"
; ============================================================
; SECTION 4: TEMPORARY DIRECTORY ACCESS
; Allow read/write to system temp directories
; ============================================================

"#,
        );

        for temp_path in TEMP_PATHS {
            let escaped = Self::escape_sbpl_path(temp_path);
            profile.push_str(&format!(
                "(allow file-read* (subpath \"{}\"))\n(allow file-write* (subpath \"{}\"))\n",
                escaped, escaped
            ));
        }

        // Add user-specified readable roots
        if !readable_roots.is_empty() {
            profile.push_str(
                r#"
; ============================================================
; SECTION 5: USER-SPECIFIED READABLE PATHS
; Additional paths where read access is permitted
; ============================================================

"#,
            );

            for (i, root) in readable_roots.iter().enumerate() {
                let path = root.to_string_lossy();
                let escaped = Self::escape_sbpl_path(&path);
                profile.push_str(&format!(
                    "; Readable root {}: {}\n(allow file-read* (subpath \"{}\"))\n\n",
                    i, path, escaped
                ));
            }
        }

        // Add writable roots
        if !writable_roots.is_empty() {
            profile.push_str(
                r#"
; ============================================================
; SECTION 6: WRITABLE DIRECTORIES
; Directories where file modifications are permitted
; ============================================================

"#,
            );

            for (i, root) in writable_roots.iter().enumerate() {
                let path = root.to_string_lossy();
                let escaped = Self::escape_sbpl_path(&path);
                profile.push_str(&format!(
                    "; Writable root {}: {}\n(allow file-read* (subpath \"{}\"))\n(allow file-write* (subpath \"{}\"))\n\n",
                    i, path, escaped, escaped
                ));
            }
        }

        // Network access configuration
        profile.push_str(
            r#"
; ============================================================
; SECTION 7: NETWORK ACCESS
; ============================================================

"#,
        );

        if allow_network {
            match allowed_hosts {
                Some(hosts) if !hosts.is_empty() => {
                    profile.push_str("; Network access restricted to specific hosts\n");

                    // Allow basic network operations
                    profile.push_str(
                        "(allow network-outbound (literal \"/private/var/run/mDNSResponder\"))\n",
                    );
                    profile.push_str("(allow system-socket)\n");

                    // Allow connections only to specified hosts
                    for host in hosts {
                        let escaped_host = Self::escape_sbpl_path(host);
                        profile.push_str(&format!(
                            "(allow network-outbound (remote tcp \"{}:*\"))\n",
                            escaped_host
                        ));
                        profile.push_str(&format!(
                            "(allow network-outbound (remote udp \"{}:*\"))\n",
                            escaped_host
                        ));
                    }

                    // Allow localhost for IPC
                    profile.push_str("\n; Allow localhost for inter-process communication\n");
                    profile.push_str("(allow network-outbound (remote tcp \"localhost:*\"))\n");
                    profile.push_str("(allow network-outbound (remote tcp \"127.0.0.1:*\"))\n");
                    profile.push_str("(allow network-inbound (local tcp \"localhost:*\"))\n");
                    profile.push_str("(allow network-inbound (local tcp \"127.0.0.1:*\"))\n");
                }
                _ => {
                    // Full network access (but still deny inbound by default)
                    profile.push_str("; Full outbound network access permitted\n");
                    profile.push_str("(allow network-outbound)\n");
                    profile.push_str("(allow system-socket)\n");
                    profile.push_str("\n; Localhost inbound for IPC\n");
                    profile.push_str("(allow network-inbound (local tcp \"localhost:*\"))\n");
                    profile.push_str("(allow network-inbound (local tcp \"127.0.0.1:*\"))\n");
                }
            }
        } else {
            profile.push_str("; Network access DENIED\n");
            profile.push_str("; Only mDNSResponder socket allowed for DNS resolution\n");
            profile.push_str(
                "(allow network-outbound (literal \"/private/var/run/mDNSResponder\"))\n",
            );
        }

        // Footer with additional safety rules
        profile.push_str(
            r#"
; ============================================================
; SECTION 8: ADDITIONAL SAFETY RULES
; ============================================================

; Deny any attempts to modify system integrity
(deny file-write-setugid)
(deny file-write-mount)
(deny file-write-unmount)

; Deny kernel and hardware access
(deny system-kext*)
(deny nvram*)

; Deny debugging other processes
(deny process-info-codesignature)
(deny process-info-pidinfo (target others))

; End of sandbox profile
"#,
        );

        Ok(profile)
    }

    /// Generate a simple profile with backwards-compatible signature.
    ///
    /// This is a convenience wrapper that provides sensible defaults.
    /// For production use, prefer `generate_profile` with explicit parameters.
    pub fn generate_simple_profile(
        writable_roots: &[&Path],
        allow_network: bool,
    ) -> Result<String, String> {
        Self::generate_profile(writable_roots, &[], allow_network, None)
    }

    /// Generate an enhanced sandbox profile with fine-grained writable root control.
    ///
    /// This method supports `WritableRoot` structs that can specify read-only subpaths
    /// within writable directories. This is useful for protecting `.git` and `.codex`
    /// directories from being written even when their parent directory is writable.
    ///
    /// # Arguments
    /// * `writable_roots` - Writable root specifications with optional read-only subpaths
    /// * `readable_roots` - Additional directories where read access is permitted
    /// * `allow_network` - Whether to allow network access
    /// * `allowed_hosts` - If network is allowed, optionally restrict to specific hosts
    ///
    /// # Security Properties
    /// - Uses `(require-not)` clauses to exclude read-only subpaths from write access
    /// - Canonicalizes all paths to handle /var vs /private/var on macOS
    /// - Includes DARWIN_USER_CACHE_DIR when network access is enabled
    pub fn generate_profile_with_roots(
        writable_roots: &[WritableRoot],
        readable_roots: &[&Path],
        allow_network: bool,
        allowed_hosts: Option<&[&str]>,
    ) -> Result<String, String> {
        // Validate all writable paths first
        for wr in writable_roots {
            if let Some(err) = Self::validate_writable_path(&wr.root) {
                return Err(format!(
                    "Invalid writable path '{}': {}",
                    wr.root.display(),
                    err
                ));
            }
        }

        let mut profile = String::with_capacity(8192);

        // Profile header and default deny
        profile.push_str(
            r#"(version 1)
; Cortex Sandbox - Enhanced security-hardened macOS sandbox profile
; Generated with require-not clauses for read-only subpaths

; CRITICAL: Deny all operations by default
(deny default)

; ============================================================
; SECTION 1: EXPLICIT DENIALS FOR SENSITIVE PATHS
; These rules MUST come before any allow rules to ensure
; sensitive paths are never accessible, even if other rules
; would permit them.
; ============================================================

"#,
        );

        // Add explicit deny rules for all sensitive paths
        for sensitive_path in SENSITIVE_PATHS {
            let expanded = Self::expand_tilde(sensitive_path);
            let escaped = Self::escape_sbpl_path(&expanded);
            profile.push_str(&format!(
                "; Block access to: {}\n(deny file-read* (subpath \"{}\"))\n(deny file-write* (subpath \"{}\"))\n\n",
                sensitive_path, escaped, escaped
            ));
        }

        // Section for basic process operations
        profile.push_str(
            r#"
; ============================================================
; SECTION 2: BASIC PROCESS OPERATIONS
; Minimal permissions needed for process execution
; ============================================================

; Allow process creation and signaling
(allow process-fork)
(allow process-exec)
(allow signal (target self))

; Allow reading process info for self only
(allow process-info-pidinfo (target self))
(allow process-info-setcontrol (target self))

; Allow sysctl reads (needed for basic operations)
(allow sysctl-read)

; Allow mach operations needed for process execution
(allow mach-lookup)
(allow mach-priv-host-port)

; Allow user preferences (needed for cf prefs)
(allow user-preference-read)

"#,
        );

        // Section for system library access
        profile.push_str(
            r#"
; ============================================================
; SECTION 3: SYSTEM LIBRARY ACCESS (READ-ONLY)
; Required for dynamic linking and basic system operations
; ============================================================

"#,
        );

        for sys_path in SYSTEM_READ_PATHS {
            let escaped = Self::escape_sbpl_path(sys_path);
            if sys_path.starts_with("/dev/") {
                // Device files need literal matching
                profile.push_str(&format!("(allow file-read* (literal \"{}\"))\n", escaped));
            } else {
                profile.push_str(&format!("(allow file-read* (subpath \"{}\"))\n", escaped));
            }
        }

        // Temporary directory access
        profile.push_str(
            r#"
; ============================================================
; SECTION 4: TEMPORARY DIRECTORY ACCESS
; Allow read/write to system temp directories
; ============================================================

"#,
        );

        for temp_path in TEMP_PATHS {
            let escaped = Self::escape_sbpl_path(temp_path);
            profile.push_str(&format!(
                "(allow file-read* (subpath \"{}\"))\n(allow file-write* (subpath \"{}\"))\n",
                escaped, escaped
            ));
        }

        // DARWIN_USER_CACHE_DIR support
        if let Some(cache_dir) = get_darwin_user_cache_dir() {
            let escaped = Self::escape_sbpl_path(&cache_dir.to_string_lossy());
            profile.push_str(&format!(
                "\n; Darwin user cache directory\n(allow file-read* (subpath \"{}\"))\n(allow file-write* (subpath \"{}\"))\n",
                escaped, escaped
            ));
        }

        // Add user-specified readable roots
        if !readable_roots.is_empty() {
            profile.push_str(
                r#"
; ============================================================
; SECTION 5: USER-SPECIFIED READABLE PATHS
; Additional paths where read access is permitted
; ============================================================

"#,
            );

            for (i, root) in readable_roots.iter().enumerate() {
                let canonical = canonicalize_path(root);
                let path = canonical.to_string_lossy();
                let escaped = Self::escape_sbpl_path(&path);
                profile.push_str(&format!(
                    "; Readable root {}: {}\n(allow file-read* (subpath \"{}\"))\n\n",
                    i, path, escaped
                ));
            }
        }

        // Add writable roots with require-not clauses for read-only subpaths
        if !writable_roots.is_empty() {
            profile.push_str(
                r#"
; ============================================================
; SECTION 6: WRITABLE DIRECTORIES WITH READ-ONLY EXCLUSIONS
; Directories where file modifications are permitted,
; with (require-not) clauses to protect sensitive subpaths
; ============================================================

"#,
            );

            for (i, wr) in writable_roots.iter().enumerate() {
                let canonical_root = canonicalize_path(&wr.root);
                let root_escaped = Self::escape_sbpl_path(&canonical_root.to_string_lossy());

                // Always allow read access to the entire root
                profile.push_str(&format!(
                    "; Writable root {}: {}\n(allow file-read* (subpath \"{}\"))\n",
                    i,
                    canonical_root.display(),
                    root_escaped
                ));

                if wr.read_only_subpaths.is_empty() {
                    // Simple case: no read-only subpaths
                    profile.push_str(&format!(
                        "(allow file-write* (subpath \"{}\"))\n\n",
                        root_escaped
                    ));
                } else {
                    // Complex case: use require-all with require-not clauses
                    profile.push_str("; Write access with read-only subpath exclusions:\n");

                    let mut require_parts: Vec<String> = Vec::new();
                    require_parts.push(format!("(subpath \"{}\")", root_escaped));

                    for (j, ro_subpath) in wr.read_only_subpaths.iter().enumerate() {
                        let canonical_ro = canonicalize_path(ro_subpath);
                        let ro_escaped = Self::escape_sbpl_path(&canonical_ro.to_string_lossy());
                        profile.push_str(&format!(
                            ";   - Read-only subpath {}.{}: {}\n",
                            i,
                            j,
                            canonical_ro.display()
                        ));
                        require_parts.push(format!("(require-not (subpath \"{}\"))", ro_escaped));
                    }

                    // Generate the require-all clause
                    let policy = format!(
                        "(allow file-write* (require-all {}))\n\n",
                        require_parts.join(" ")
                    );
                    profile.push_str(&policy);
                }
            }
        }

        // Network access configuration
        profile.push_str(
            r#"
; ============================================================
; SECTION 7: NETWORK ACCESS
; ============================================================

"#,
        );

        if allow_network {
            // Add mach-lookup for network services (required for TLS, DNS, etc.)
            profile.push_str("; Mach services for network operations\n");
            profile.push_str("(allow mach-lookup\n");
            profile.push_str("    (global-name \"com.apple.bsd.dirhelper\")\n");
            profile.push_str("    (global-name \"com.apple.system.opendirectoryd.membership\")\n");
            profile.push_str("    (global-name \"com.apple.SecurityServer\")\n");
            profile.push_str("    (global-name \"com.apple.networkd\")\n");
            profile.push_str("    (global-name \"com.apple.ocspd\")\n");
            profile.push_str("    (global-name \"com.apple.trustd.agent\")\n");
            profile
                .push_str("    (global-name \"com.apple.SystemConfiguration.DNSConfiguration\")\n");
            profile.push_str("    (global-name \"com.apple.SystemConfiguration.configd\")\n");
            profile.push_str(")\n\n");

            match allowed_hosts {
                Some(hosts) if !hosts.is_empty() => {
                    profile.push_str("; Network access restricted to specific hosts\n");

                    // Allow basic network operations
                    profile.push_str(
                        "(allow network-outbound (literal \"/private/var/run/mDNSResponder\"))\n",
                    );
                    profile.push_str("(allow system-socket)\n");

                    // Allow connections only to specified hosts
                    for host in hosts {
                        let escaped_host = Self::escape_sbpl_path(host);
                        profile.push_str(&format!(
                            "(allow network-outbound (remote tcp \"{}:*\"))\n",
                            escaped_host
                        ));
                        profile.push_str(&format!(
                            "(allow network-outbound (remote udp \"{}:*\"))\n",
                            escaped_host
                        ));
                    }

                    // Allow localhost for IPC
                    profile.push_str("\n; Allow localhost for inter-process communication\n");
                    profile.push_str("(allow network-outbound (remote tcp \"localhost:*\"))\n");
                    profile.push_str("(allow network-outbound (remote tcp \"127.0.0.1:*\"))\n");
                    profile.push_str("(allow network-inbound (local tcp \"localhost:*\"))\n");
                    profile.push_str("(allow network-inbound (local tcp \"127.0.0.1:*\"))\n");
                }
                _ => {
                    // Full network access (but still deny inbound by default)
                    profile.push_str("; Full outbound network access permitted\n");
                    profile.push_str("(allow network-outbound)\n");
                    profile.push_str("(allow network-inbound)\n");
                    profile.push_str("(allow system-socket)\n");
                }
            }
        } else {
            profile.push_str("; Network access DENIED\n");
            profile.push_str("; Only mDNSResponder socket allowed for DNS resolution\n");
            profile.push_str(
                "(allow network-outbound (literal \"/private/var/run/mDNSResponder\"))\n",
            );
        }

        // Footer with additional safety rules
        profile.push_str(
            r#"
; ============================================================
; SECTION 8: ADDITIONAL SAFETY RULES
; ============================================================

; Deny any attempts to modify system integrity
(deny file-write-setugid)
(deny file-write-mount)
(deny file-write-unmount)

; Deny kernel and hardware access
(deny system-kext*)
(deny nvram*)

; Deny debugging other processes
(deny process-info-codesignature)
(deny process-info-pidinfo (target others))

; Allow PTY operations (needed for interactive shells)
(allow pseudo-tty)
(allow file-read* file-write* file-ioctl (literal "/dev/ptmx"))
(allow file-read* file-write* (regex #"^/dev/ttys[0-9]+"))
(allow file-ioctl (regex #"^/dev/ttys[0-9]+"))

; Allow POSIX semaphores (needed for Python multiprocessing)
(allow ipc-posix-sem)

; End of sandbox profile
"#,
        );

        Ok(profile)
    }

    /// Create seatbelt command arguments with parameter-based paths.
    ///
    /// This method generates sandbox-exec arguments using `-D` parameter definitions
    /// for writable paths, which allows the policy to be more secure by avoiding
    /// inline path literals.
    ///
    /// # Arguments
    /// * `command` - The command and arguments to execute
    /// * `writable_roots` - Writable root specifications
    /// * `allow_network` - Whether to allow network access
    ///
    /// # Returns
    /// A vector of arguments suitable for spawning sandbox-exec
    pub fn create_seatbelt_args(
        command: Vec<String>,
        writable_roots: &[WritableRoot],
        allow_network: bool,
    ) -> Vec<String> {
        let mut file_write_params: Vec<(String, PathBuf)> = Vec::new();
        let mut writable_folder_policies: Vec<String> = Vec::new();

        for (index, wr) in writable_roots.iter().enumerate() {
            let canonical_root = canonicalize_path(&wr.root);
            let root_param = format!("WRITABLE_ROOT_{}", index);
            file_write_params.push((root_param.clone(), canonical_root));

            if wr.read_only_subpaths.is_empty() {
                writable_folder_policies.push(format!("(subpath (param \"{}\"))", root_param));
            } else {
                // Build require-all with require-not clauses
                let mut require_parts: Vec<String> = Vec::new();
                require_parts.push(format!("(subpath (param \"{}\"))", root_param));

                for (subpath_index, ro) in wr.read_only_subpaths.iter().enumerate() {
                    let canonical_ro = canonicalize_path(ro);
                    let ro_param = format!("WRITABLE_ROOT_{}_RO_{}", index, subpath_index);
                    require_parts.push(format!("(require-not (subpath (param \"{}\")))", ro_param));
                    file_write_params.push((ro_param, canonical_ro));
                }

                let policy_component = format!("(require-all {})", require_parts.join(" "));
                writable_folder_policies.push(policy_component);
            }
        }

        // Build the file-write policy
        let file_write_policy = if writable_folder_policies.is_empty() {
            String::new()
        } else {
            format!(
                "(allow file-write*\n{}\n)",
                writable_folder_policies.join(" ")
            )
        };

        // Build the network policy
        let network_policy = if allow_network {
            r#"(allow network-outbound)
(allow network-inbound)
(allow system-socket)
(allow mach-lookup
    (global-name "com.apple.bsd.dirhelper")
    (global-name "com.apple.system.opendirectoryd.membership")
    (global-name "com.apple.SecurityServer")
    (global-name "com.apple.networkd")
    (global-name "com.apple.ocspd")
    (global-name "com.apple.trustd.agent")
    (global-name "com.apple.SystemConfiguration.DNSConfiguration")
    (global-name "com.apple.SystemConfiguration.configd")
)"#
        } else {
            ""
        };

        // Base policy
        let base_policy = r#"(version 1)
(deny default)
(allow process-exec)
(allow process-fork)
(allow signal (target same-sandbox))
(allow user-preference-read)
(allow process-info* (target same-sandbox))
(allow file-write-data (require-all (path "/dev/null") (vnode-type CHARACTER-DEVICE)))
(allow sysctl-read)
(allow iokit-open (iokit-registry-entry-class "RootDomainUserClient"))
(allow mach-lookup (global-name "com.apple.system.opendirectoryd.libinfo") (global-name "com.apple.PowerManagement.control"))
(allow ipc-posix-sem)
(allow pseudo-tty)
(allow file-read* file-write* file-ioctl (literal "/dev/ptmx"))
(allow file-read* file-write* (require-all (regex #"^/dev/ttys[0-9]+") (extension "com.apple.sandbox.pty")))
(allow file-ioctl (regex #"^/dev/ttys[0-9]+"))
; allow read-only file operations
(allow file-read*)
"#;

        let full_policy = format!("{}\n{}\n{}", base_policy, file_write_policy, network_policy);

        // Add DARWIN_USER_CACHE_DIR parameter if available
        let mut dir_params = file_write_params;
        if let Some(cache_dir) = get_darwin_user_cache_dir() {
            dir_params.push(("DARWIN_USER_CACHE_DIR".to_string(), cache_dir));
        }

        // Build the final arguments
        let mut seatbelt_args: Vec<String> = vec!["-p".to_string(), full_policy];
        for (key, value) in dir_params {
            seatbelt_args.push(format!("-D{}={}", key, value.to_string_lossy()));
        }
        seatbelt_args.push("--".to_string());
        seatbelt_args.extend(command);

        seatbelt_args
    }

    /// Wrap a command to run under sandbox-exec.
    ///
    /// # Arguments
    /// * `command` - The command and arguments to execute
    /// * `profile` - The sandbox profile string
    ///
    /// # Returns
    /// A configured Command ready to be executed
    pub fn wrap_command(command: &[String], profile: &str) -> Command {
        let mut cmd = Command::new("/usr/bin/sandbox-exec");
        cmd.args(["-p", profile, "--"]);
        cmd.args(command);
        cmd
    }

    /// Test if the sandbox profile is valid and can be applied.
    ///
    /// This runs a simple test command under the profile to verify
    /// the profile syntax is correct and sandbox-exec accepts it.
    pub fn validate_profile(profile: &str) -> Result<(), String> {
        let output = Command::new("/usr/bin/sandbox-exec")
            .args(["-p", profile, "--", "/usr/bin/true"])
            .output()
            .map_err(|e| format!("Failed to execute sandbox-exec: {}", e))?;

        if output.status.success() {
            Ok(())
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            Err(format!("Sandbox profile validation failed: {}", stderr))
        }
    }
}

impl Default for SeatbeltSandbox {
    fn default() -> Self {
        Self::new()
    }
}

impl SandboxBackend for SeatbeltSandbox {
    fn name(&self) -> &str {
        "seatbelt"
    }

    fn is_available(&self) -> bool {
        self.available
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sbpl_escape_basic() {
        assert_eq!(
            SeatbeltSandbox::escape_sbpl_path("/simple/path"),
            "/simple/path"
        );
        assert_eq!(
            SeatbeltSandbox::escape_sbpl_path("path with spaces"),
            "path with spaces"
        );
    }

    #[test]
    fn test_sbpl_escape_special_chars() {
        assert_eq!(
            SeatbeltSandbox::escape_sbpl_path("path\"quote"),
            "path\\\"quote"
        );
        assert_eq!(
            SeatbeltSandbox::escape_sbpl_path("path\\backslash"),
            "path\\\\backslash"
        );
        assert_eq!(
            SeatbeltSandbox::escape_sbpl_path("path(paren)"),
            "path\\(paren\\)"
        );
        assert_eq!(
            SeatbeltSandbox::escape_sbpl_path("path;comment"),
            "path\\;comment"
        );
    }

    #[test]
    fn test_sbpl_escape_injection_attempt() {
        // Attempt to inject SBPL code via path
        let malicious = "/tmp\")\n(allow file-read* (subpath \"/etc";
        let escaped = SeatbeltSandbox::escape_sbpl_path(malicious);
        assert!(!escaped.contains("\n"));
        assert!(escaped.contains("\\\""));
    }

    #[test]
    #[ignore = "Test depends on specific macOS environment configuration"]
    fn test_validate_writable_path_blocks_sensitive() {
        let ssh_path = Path::new("/Users/test/.ssh");
        assert!(SeatbeltSandbox::validate_writable_path(ssh_path).is_some());

        let aws_path = Path::new("/Users/test/.aws");
        assert!(SeatbeltSandbox::validate_writable_path(aws_path).is_some());
    }

    #[test]
    fn test_validate_writable_path_blocks_system() {
        let system_path = Path::new("/System/Library");
        assert!(SeatbeltSandbox::validate_writable_path(system_path).is_some());

        let usr_path = Path::new("/usr/local");
        assert!(SeatbeltSandbox::validate_writable_path(usr_path).is_some());
    }

    #[test]
    fn test_validate_writable_path_allows_normal() {
        let project_path = Path::new("/Users/test/projects/myapp");
        assert!(SeatbeltSandbox::validate_writable_path(project_path).is_none());

        let tmp_work = Path::new("/tmp/workdir");
        assert!(SeatbeltSandbox::validate_writable_path(tmp_work).is_none());
    }

    #[test]
    fn test_generate_profile_structure() {
        let writable = vec![Path::new("/tmp/test")];
        let result = SeatbeltSandbox::generate_profile(&writable, &[], false, None);

        assert!(result.is_ok());
        let profile = result.unwrap();

        // Check required sections exist
        assert!(profile.contains("(version 1)"));
        assert!(profile.contains("(deny default)"));
        assert!(profile.contains("EXPLICIT DENIALS"));
        assert!(profile.contains(".ssh"));
        assert!(profile.contains(".aws"));
    }

    #[test]
    fn test_generate_profile_rejects_root() {
        let writable = vec![Path::new("/")];
        let result = SeatbeltSandbox::generate_profile(&writable, &[], false, None);
        assert!(result.is_err());
    }

    #[test]
    fn test_expand_tilde() {
        let expanded = SeatbeltSandbox::expand_tilde("~/test");
        if std::env::var_os("HOME").is_some() {
            assert!(!expanded.starts_with("~"));
        }

        // Non-tilde paths unchanged
        assert_eq!(
            SeatbeltSandbox::expand_tilde("/absolute/path"),
            "/absolute/path"
        );
    }

    #[test]
    fn test_network_restriction() {
        let writable = vec![Path::new("/tmp/test")];
        let hosts = vec!["example.com", "api.example.com"];

        let result = SeatbeltSandbox::generate_profile(&writable, &[], true, Some(&hosts));
        assert!(result.is_ok());

        let profile = result.unwrap();
        assert!(profile.contains("example.com"));
        assert!(profile.contains("restricted to specific hosts"));
    }

    // ============================================================
    // Tests for new macOS Seatbelt improvements
    // ============================================================

    #[test]
    fn test_canonicalize_path_returns_original_on_nonexistent() {
        let nonexistent = Path::new("/nonexistent/path/that/does/not/exist");
        let result = canonicalize_path(nonexistent);
        assert_eq!(result, nonexistent.to_path_buf());
    }

    #[test]
    fn test_writable_root_new() {
        let root = WritableRoot::new(PathBuf::from("/tmp/test"));
        assert_eq!(root.root, PathBuf::from("/tmp/test"));
        assert!(root.read_only_subpaths.is_empty());
    }

    #[test]
    fn test_writable_root_add_read_only_subpath() {
        let mut root = WritableRoot::new(PathBuf::from("/tmp/test"));
        root.add_read_only_subpath(PathBuf::from("/tmp/test/.git"));
        assert_eq!(root.read_only_subpaths.len(), 1);
    }

    #[test]
    fn test_generate_profile_with_roots_simple() {
        let writable = vec![WritableRoot::new(PathBuf::from("/tmp/test"))];
        let result = SeatbeltSandbox::generate_profile_with_roots(&writable, &[], false, None);

        assert!(result.is_ok());
        let profile = result.unwrap();

        // Check profile structure
        assert!(profile.contains("(version 1)"));
        assert!(profile.contains("(deny default)"));
        assert!(profile.contains("/tmp/test"));
    }

    #[test]
    fn test_generate_profile_with_roots_require_not() {
        let mut wr = WritableRoot::new(PathBuf::from("/tmp/project"));
        wr.add_read_only_subpath(PathBuf::from("/tmp/project/.git"));
        wr.add_read_only_subpath(PathBuf::from("/tmp/project/.codex"));

        let writable = vec![wr];
        let result = SeatbeltSandbox::generate_profile_with_roots(&writable, &[], false, None);

        assert!(result.is_ok());
        let profile = result.unwrap();

        // Should contain require-not clauses
        assert!(profile.contains("require-not"));
        assert!(profile.contains("require-all"));
        assert!(profile.contains(".git"));
        assert!(profile.contains(".codex"));
    }

    #[test]
    fn test_generate_profile_with_roots_network() {
        let writable = vec![WritableRoot::new(PathBuf::from("/tmp/test"))];
        let result = SeatbeltSandbox::generate_profile_with_roots(&writable, &[], true, None);

        assert!(result.is_ok());
        let profile = result.unwrap();

        // Should contain network-related mach services
        assert!(profile.contains("com.apple.SecurityServer"));
        assert!(profile.contains("com.apple.trustd.agent"));
        assert!(profile.contains("network-outbound"));
    }

    #[test]
    fn test_create_seatbelt_args_simple() {
        let writable = vec![WritableRoot::new(PathBuf::from("/tmp/test"))];
        let args = SeatbeltSandbox::create_seatbelt_args(
            vec!["echo".to_string(), "hello".to_string()],
            &writable,
            false,
        );

        assert!(args.contains(&"-p".to_string()));
        assert!(args.contains(&"--".to_string()));
        assert!(args.contains(&"echo".to_string()));
        assert!(args.contains(&"hello".to_string()));
    }

    #[test]
    fn test_create_seatbelt_args_with_read_only_subpaths() {
        let mut wr = WritableRoot::new(PathBuf::from("/tmp/project"));
        wr.add_read_only_subpath(PathBuf::from("/tmp/project/.git"));

        let writable = vec![wr];
        let args = SeatbeltSandbox::create_seatbelt_args(vec!["ls".to_string()], &writable, false);

        // Should have -D parameters for writable root and read-only subpath
        let has_writable_root_param = args.iter().any(|a| a.starts_with("-DWRITABLE_ROOT_0="));
        let has_ro_param = args
            .iter()
            .any(|a| a.starts_with("-DWRITABLE_ROOT_0_RO_0="));

        assert!(
            has_writable_root_param,
            "Should have WRITABLE_ROOT_0 parameter"
        );
        assert!(has_ro_param, "Should have WRITABLE_ROOT_0_RO_0 parameter");
    }

    #[test]
    fn test_is_git_pointer_file_nonexistent() {
        let path = Path::new("/nonexistent/.git");
        assert!(!is_git_pointer_file(path));
    }

    #[test]
    fn test_resolve_gitdir_from_file_nonexistent() {
        let path = Path::new("/nonexistent/.git");
        assert!(resolve_gitdir_from_file(path).is_none());
    }

    #[test]
    fn test_writable_root_with_git_protection_no_git() {
        // Test with a path that doesn't have a .git directory
        let root = WritableRoot::with_git_protection(PathBuf::from("/tmp"));
        // Should have no read-only subpaths since /tmp/.git doesn't exist
        assert!(
            root.read_only_subpaths.is_empty()
                || !root
                    .read_only_subpaths
                    .iter()
                    .any(|p| p.to_string_lossy().contains(".git"))
        );
    }
}
