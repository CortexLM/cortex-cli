//! Input validation utilities for MCP commands.
//!
//! This module provides validation functions for server names, URLs,
//! environment variables, and command arguments to ensure security and correctness.

use anyhow::{Result, bail};

// ============================================================================
// Input Validation Constants
// ============================================================================

/// Maximum length for server names (prevents DoS and storage issues)
pub(crate) const MAX_SERVER_NAME_LENGTH: usize = 64;

/// Maximum length for URLs (reasonable limit for HTTP URLs)
pub(crate) const MAX_URL_LENGTH: usize = 2048;

/// Maximum length for environment variable names
pub(crate) const MAX_ENV_VAR_NAME_LENGTH: usize = 256;

/// Maximum length for environment variable values
pub(crate) const MAX_ENV_VAR_VALUE_LENGTH: usize = 4096;

/// Maximum number of environment variables per server
pub(crate) const MAX_ENV_VARS: usize = 50;

/// Maximum number of command arguments
pub(crate) const MAX_COMMAND_ARGS: usize = 100;

/// Maximum length for a single command argument
pub(crate) const MAX_COMMAND_ARG_LENGTH: usize = 4096;

/// Allowed URL schemes for MCP HTTP transport (including WebSocket)
const ALLOWED_URL_SCHEMES: &[&str] = &["http", "https", "ws", "wss"];

/// Dangerous URL patterns that should be blocked
const BLOCKED_URL_PATTERNS: &[&str] = &[
    "javascript:",
    "data:",
    "file:",
    "ftp:",
    "localhost", // Require explicit localhost allowance
    "127.0.0.1",
    "0.0.0.0",
    "[::1]",
    "169.254.", // Link-local
    "10.",      // Private network
    "192.168.", // Private network
    "172.16.",  // Private network start
    "172.17.",
    "172.18.",
    "172.19.",
    "172.20.",
    "172.21.",
    "172.22.",
    "172.23.",
    "172.24.",
    "172.25.",
    "172.26.",
    "172.27.",
    "172.28.",
    "172.29.",
    "172.30.",
    "172.31.", // Private network end
];

// ============================================================================
// URL Validation
// ============================================================================

/// Validates and sanitizes a URL for MCP HTTP/WebSocket transport.
///
/// # Validation Rules:
/// - Must not exceed maximum length
/// - Must use allowed schemes (http/https/ws/wss)
/// - Must not contain dangerous patterns (unless allow_local is true)
/// - Must be a valid URL format
pub(crate) fn validate_url(url: &str) -> Result<()> {
    validate_url_internal(url, false)
}

/// Validates URL with option to allow local addresses.
pub(crate) fn validate_url_internal(url: &str, allow_local: bool) -> Result<()> {
    // Check length
    if url.is_empty() {
        bail!("URL cannot be empty");
    }
    if url.len() > MAX_URL_LENGTH {
        bail!(
            "URL exceeds maximum length of {} characters",
            MAX_URL_LENGTH
        );
    }

    // Check for null bytes
    if url.contains('\0') {
        bail!("URL contains null bytes");
    }

    let url_lower = url.to_lowercase();

    // Check scheme - must start with http://, https://, ws://, or wss://
    let has_valid_scheme = ALLOWED_URL_SCHEMES
        .iter()
        .any(|&scheme| url_lower.starts_with(&format!("{}://", scheme)));
    if !has_valid_scheme {
        bail!(
            "URL must start with http://, https://, ws://, or wss://. Got: {}",
            url.chars().take(20).collect::<String>()
        );
    }

    // Check for blocked patterns (skip if allow_local is true)
    if !allow_local {
        for pattern in BLOCKED_URL_PATTERNS {
            if url_lower.contains(pattern) {
                bail!(
                    "URL contains blocked pattern '{}'. For security, local/private network URLs are not allowed by default. \
                     Use --allow-local flag to enable local development servers.",
                    pattern
                );
            }
        }
    }

    // Extract host portion for validation (simple parsing)
    let after_scheme = if url_lower.starts_with("https://") {
        &url[8..]
    } else if url_lower.starts_with("http://") {
        &url[7..]
    } else if url_lower.starts_with("wss://") {
        &url[6..]
    } else if url_lower.starts_with("ws://") {
        &url[5..]
    } else {
        bail!("Invalid URL scheme");
    };

    // Host should be non-empty (check up to first / or end)
    let host_end = after_scheme.find('/').unwrap_or(after_scheme.len());
    let host_port = &after_scheme[..host_end];

    if host_port.is_empty() {
        bail!("URL must contain a valid host");
    }

    // Remove port if present to check host
    let host = host_port.split(':').next().unwrap_or(host_port);
    if host.is_empty() {
        bail!("URL must contain a valid host");
    }

    // Check for path traversal attempts in the path portion
    if let Some(path_start) = after_scheme.find('/') {
        let path = &after_scheme[path_start..];
        if path.contains("..") {
            bail!("URL path contains potentially dangerous path traversal patterns");
        }
    }

    // Check for control characters
    for c in url.chars() {
        if c.is_control() && c != '\t' {
            bail!("URL contains control characters");
        }
    }

    Ok(())
}

// ============================================================================
// Environment Variable Validation
// ============================================================================

/// Validates environment variable name.
pub(crate) fn validate_env_var_name(name: &str) -> Result<()> {
    if name.is_empty() {
        bail!("Environment variable name cannot be empty");
    }
    if name.len() > MAX_ENV_VAR_NAME_LENGTH {
        bail!(
            "Environment variable name exceeds maximum length of {} characters",
            MAX_ENV_VAR_NAME_LENGTH
        );
    }
    // Env var names should be alphanumeric with underscores
    if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        bail!(
            "Environment variable name '{}' contains invalid characters. Use only letters, numbers, and underscores.",
            name
        );
    }
    // Should not start with a digit
    if name
        .chars()
        .next()
        .map(|c| c.is_ascii_digit())
        .unwrap_or(false)
    {
        bail!("Environment variable name cannot start with a digit");
    }
    Ok(())
}

/// Validates environment variable value.
pub(crate) fn validate_env_var_value(value: &str) -> Result<()> {
    if value.len() > MAX_ENV_VAR_VALUE_LENGTH {
        bail!(
            "Environment variable value exceeds maximum length of {} characters",
            MAX_ENV_VAR_VALUE_LENGTH
        );
    }
    // Check for null bytes which could cause issues
    if value.contains('\0') {
        bail!("Environment variable value contains null bytes");
    }
    Ok(())
}

/// Validates bearer token environment variable name.
pub(crate) fn validate_bearer_token_env_var(var_name: &str) -> Result<()> {
    validate_env_var_name(var_name)?;
    // Additional checks for token env vars
    let upper = var_name.to_uppercase();
    if upper.contains("PASSWORD") || upper.contains("PASSWD") {
        // Warn but don't block - just log
        tracing::warn!(
            "Bearer token env var '{}' contains 'PASSWORD' - ensure this is intentional",
            var_name
        );
    }
    Ok(())
}

// ============================================================================
// Command Argument Validation
// ============================================================================

/// Check if a string looks like a URL (http:// or https://).
fn looks_like_url(s: &str) -> bool {
    let lower = s.to_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

/// Validates command arguments for stdio transport.
pub(crate) fn validate_command_args(args: &[String]) -> Result<()> {
    if args.is_empty() {
        bail!("Command cannot be empty");
    }
    if args.len() > MAX_COMMAND_ARGS {
        bail!(
            "Too many command arguments ({}). Maximum allowed is {}",
            args.len(),
            MAX_COMMAND_ARGS
        );
    }

    // Check if the first argument (command) looks like a URL - common mistake (#2044, #2046)
    if let Some(first_arg) = args.first()
        && looks_like_url(first_arg)
    {
        bail!(
            "Remote MCP URLs are not supported for stdio transport.\n\n\
                 The command '{}' looks like a URL. For remote MCP servers, use:\n\
                 \x20 cortex mcp add <name> --url {}\n\n\
                 For local stdio servers, provide a command to execute:\n\
                 \x20 cortex mcp add <name> -- npx @example/server\n\
                 \x20 cortex mcp add <name> -- python -m my_server",
            first_arg,
            first_arg
        );
    }

    for (i, arg) in args.iter().enumerate() {
        if arg.len() > MAX_COMMAND_ARG_LENGTH {
            bail!(
                "Command argument {} exceeds maximum length of {} characters",
                i + 1,
                MAX_COMMAND_ARG_LENGTH
            );
        }
        // Check for null bytes
        if arg.contains('\0') {
            bail!("Command argument {} contains null bytes", i + 1);
        }
    }
    Ok(())
}

// ============================================================================
// Server Name Validation
// ============================================================================

/// Validates a server name for safety and correctness.
pub(crate) fn validate_server_name(name: &str) -> Result<()> {
    // Check for empty name
    if name.is_empty() {
        bail!("server name cannot be empty");
    }

    // Check length limits
    if name.len() > MAX_SERVER_NAME_LENGTH {
        bail!(
            "server name '{}' exceeds maximum length of {} characters",
            name,
            MAX_SERVER_NAME_LENGTH
        );
    }

    // Check for valid characters
    let is_valid_chars = name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');

    if !is_valid_chars {
        bail!("invalid server name '{name}' (use letters, numbers, '-', '_')");
    }

    // Must start with a letter or underscore
    let first_char = name.chars().next().unwrap();
    if first_char.is_ascii_digit() || first_char == '-' {
        bail!(
            "server name must start with a letter or underscore, not '{}'",
            first_char
        );
    }

    // Check for reserved names
    let reserved_names = [".", "..", "con", "prn", "aux", "nul"];
    if reserved_names.contains(&name.to_lowercase().as_str()) {
        bail!("server name '{}' is reserved and cannot be used", name);
    }

    Ok(())
}

// ============================================================================
// Utility Functions
// ============================================================================

/// Parse an environment variable pair from KEY=VALUE format.
pub(crate) fn parse_env_pair(raw: &str) -> Result<(String, String), String> {
    let mut parts = raw.splitn(2, '=');
    let key = parts
        .next()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "environment entries must be in KEY=VALUE form".to_string())?;
    let value = parts
        .next()
        .map(str::to_string)
        .ok_or_else(|| "environment entries must be in KEY=VALUE form".to_string())?;

    // Validate that value is not empty
    if value.is_empty() {
        return Err(format!(
            "environment variable '{}' has empty value. Use KEY=VALUE format with a non-empty value.",
            key
        ));
    }

    Ok((key.to_string(), value))
}
