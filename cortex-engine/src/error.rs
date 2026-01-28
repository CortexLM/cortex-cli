//! Error types for Cortex Engine.
//!
//! This module provides structured error codes for programmatic handling.
//! Each error variant has a unique code for automation and scripting.

use std::path::PathBuf;

use thiserror::Error;

/// Result type alias for Cortex operations.
pub type Result<T> = std::result::Result<T, CortexError>;

/// Structured error codes for programmatic handling.
///
/// Error codes are organized by category:
/// - E001-E099: Configuration errors
/// - E100-E199: Authentication errors
/// - E200-E299: Network errors
/// - E300-E399: Provider/Model errors
/// - E400-E499: Tool errors
/// - E500-E599: Sandbox errors
/// - E600-E699: File system errors
/// - E700-E799: Serialization errors
/// - E800-E899: MCP errors
/// - E900-E999: Internal/Other errors
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCode {
    // Configuration errors (E001-E099)
    /// E001: Generic configuration error
    Config = 1,
    /// E002: Configuration file not found
    ConfigNotFound = 2,
    /// E003: Invalid configuration value
    InvalidConfig = 3,

    // Authentication errors (E100-E199)
    /// E100: Generic authentication error
    Auth = 100,
    /// E101: API key not found
    ApiKeyNotFound = 101,
    /// E102: Token expired
    TokenExpired = 102,
    /// E103: Authentication failed
    AuthenticationFailed = 103,

    // Network errors (E200-E299)
    /// E200: Generic network error
    Network = 200,
    /// E201: Connection failed
    ConnectionFailed = 201,
    /// E202: Proxy error
    ProxyError = 202,
    /// E203: Request timeout
    Timeout = 203,

    // Provider/Model errors (E300-E399)
    /// E300: Generic provider error
    Provider = 300,
    /// E301: Backend unavailable
    BackendUnavailable = 301,
    /// E302: Backend error
    BackendError = 302,
    /// E303: Rate limit exceeded
    RateLimit = 303,
    /// E304: Model not found
    ModelNotFound = 304,
    /// E305: Model deprecated
    ModelDeprecated = 305,
    /// E306: Provider not found
    ProviderNotFound = 306,
    /// E307: Context window exceeded
    ContextWindowExceeded = 307,

    // Tool errors (E400-E499)
    /// E400: Tool execution failed
    ToolExecution = 400,
    /// E401: Unknown tool
    UnknownTool = 401,
    /// E402: Tool timeout
    ToolTimeout = 402,

    // Sandbox errors (E500-E599)
    /// E500: Generic sandbox error
    Sandbox = 500,
    /// E501: Sandbox not available
    SandboxNotAvailable = 501,
    /// E502: Command denied by sandbox
    SandboxDenied = 502,

    // File system errors (E600-E699)
    /// E600: Generic IO error
    Io = 600,
    /// E601: File not found
    FileNotFound = 601,
    /// E602: Permission denied
    PermissionDenied = 602,

    // Serialization errors (E700-E799)
    /// E700: JSON error
    Json = 700,
    /// E701: TOML parse error
    TomlParse = 701,

    // MCP errors (E800-E899)
    /// E800: Generic MCP error
    Mcp = 800,
    /// E801: MCP server not found
    McpServerNotFound = 801,
    /// E802: mDNS error
    MdnsError = 802,

    // Internal/Other errors (E900-E999)
    /// E900: Internal error
    Internal = 900,
    /// E901: Channel closed
    ChannelClosed = 901,
    /// E902: Operation cancelled
    Cancelled = 902,
    /// E903: Snapshot error
    Snapshot = 903,
    /// E904: Invalid input
    InvalidInput = 904,
    /// E905: Not found
    NotFound = 905,
    /// E906: Serialization error
    Serialization = 906,
    /// E999: Unknown/Other error
    Other = 999,
}

impl ErrorCode {
    /// Returns the error code as a formatted string (e.g., "E001").
    pub fn as_str(&self) -> String {
        format!("E{:03}", *self as u16)
    }

    /// Returns a brief description of the error category.
    pub fn category(&self) -> &'static str {
        let code = *self as u16;
        match code {
            1..=99 => "Configuration",
            100..=199 => "Authentication",
            200..=299 => "Network",
            300..=399 => "Provider/Model",
            400..=499 => "Tool",
            500..=599 => "Sandbox",
            600..=699 => "File System",
            700..=799 => "Serialization",
            800..=899 => "MCP",
            _ => "Internal",
        }
    }
}

impl std::fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Main error type for Cortex Engine.
#[derive(Debug, Error)]
pub enum CortexError {
    // Configuration errors
    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Configuration file not found: {path}")]
    ConfigNotFound { path: PathBuf },

    #[error("Invalid configuration: {field} - {message}")]
    InvalidConfig { field: String, message: String },

    // Authentication errors
    #[error("Authentication failed: {0}")]
    Auth(String),

    #[error("API key not found for provider: {provider}")]
    ApiKeyNotFound { provider: String },

    #[error("Token expired")]
    TokenExpired,

    // Network errors
    #[error("Network error: {0}")]
    Network(#[from] reqwest::Error),

    #[error("Connection failed to {endpoint}: {message}")]
    ConnectionFailed { endpoint: String, message: String },

    #[error("Proxy error: Failed to connect via proxy {proxy}: {message}")]
    ProxyError { proxy: String, message: String },

    #[error("Request timeout")]
    Timeout,

    // Provider errors
    #[error("Provider error: {0}")]
    Provider(String),

    #[error("Provider error: {message}")]
    ProviderError { message: String },

    #[error("Backend unavailable: {0}")]
    BackendUnavailable(String),

    #[error("Backend error: {message}")]
    BackendError { message: String },

    #[error("Authentication error: {message}")]
    AuthenticationError { message: String },

    #[error("Rate limit: {0}")]
    RateLimit(String),

    #[error("Rate limit exceeded, retry after {retry_after_secs} seconds: {message}")]
    RateLimitWithRetryAfter {
        message: String,
        retry_after_secs: u64,
    },

    // Model errors
    #[error("Model error: {0}")]
    Model(String),

    #[error("Model not found: {model}")]
    ModelNotFound { model: String },

    #[error("Model deprecated: {model}. {suggestion}")]
    ModelDeprecated { model: String, suggestion: String },

    #[error("Provider not found: {provider}")]
    ProviderNotFound { provider: String },

    #[error("Context window exceeded: {used} / {limit} tokens")]
    ContextWindowExceeded { used: i64, limit: i64 },

    #[error("Rate limit exceeded")]
    RateLimitExceeded,

    // Tool errors
    #[error("Tool execution failed: {tool} - {message}")]
    ToolExecution { tool: String, message: String },

    #[error("Unknown tool: {name}")]
    UnknownTool { name: String },

    #[error("Tool timeout: {tool} after {timeout_ms}ms")]
    ToolTimeout { tool: String, timeout_ms: u64 },

    // Sandbox errors
    #[error("Sandbox error: {0}")]
    Sandbox(String),

    #[error("Sandbox not available on this platform")]
    SandboxNotAvailable,

    #[error("Command denied by sandbox: {command}")]
    SandboxDenied { command: String },

    // File system errors
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("File not found: {path}")]
    FileNotFound { path: PathBuf },

    #[error("Permission denied: {path}")]
    PermissionDenied { path: PathBuf },

    #[error("Permission denied (possible SELinux denial): {path}. {hint}")]
    PermissionDeniedSelinux { path: PathBuf, hint: String },

    // Serialization errors
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("TOML parse error: {0}")]
    TomlParse(#[from] toml::de::Error),

    // MCP errors
    #[error("MCP error: {server} - {message}")]
    Mcp { server: String, message: String },

    #[error("MCP server not found: {server}")]
    McpServerNotFound { server: String },

    // mDNS errors
    #[error("mDNS error: {0}")]
    MdnsError(String),

    // Internal errors
    #[error("Internal error: {0}")]
    Internal(String),

    #[error("Channel closed")]
    ChannelClosed,

    #[error("Operation cancelled")]
    Cancelled,

    #[error("Snapshot error: {0}")]
    Snapshot(String),

    // Validation errors
    #[error("Invalid input: {0}")]
    InvalidInput(String),

    // Not found error
    #[error("Not found: {0}")]
    NotFound(String),

    // Serialization error
    #[error("Serialization error: {0}")]
    Serialization(String),

    // Generic
    #[error("{0}")]
    Other(#[from] anyhow::Error),
}

impl CortexError {
    /// Create an invalid input error.
    pub fn invalid_input(message: impl Into<String>) -> Self {
        Self::InvalidInput(message.into())
    }

    /// Get the structured error code for this error.
    ///
    /// Returns a unique error code that can be used for programmatic handling.
    /// Error codes are stable across versions.
    pub fn error_code(&self) -> ErrorCode {
        match self {
            // Configuration errors
            Self::Config(_) => ErrorCode::Config,
            Self::ConfigNotFound { .. } => ErrorCode::ConfigNotFound,
            Self::InvalidConfig { .. } => ErrorCode::InvalidConfig,

            // Authentication errors
            Self::Auth(_) => ErrorCode::Auth,
            Self::ApiKeyNotFound { .. } => ErrorCode::ApiKeyNotFound,
            Self::TokenExpired => ErrorCode::TokenExpired,
            Self::AuthenticationError { .. } => ErrorCode::AuthenticationFailed,

            // Network errors
            Self::Network(_) => ErrorCode::Network,
            Self::ConnectionFailed { .. } => ErrorCode::ConnectionFailed,
            Self::ProxyError { .. } => ErrorCode::ProxyError,
            Self::Timeout => ErrorCode::Timeout,

            // Provider/Model errors
            Self::Provider(_) | Self::ProviderError { .. } => ErrorCode::Provider,
            Self::BackendUnavailable(_) => ErrorCode::BackendUnavailable,
            Self::BackendError { .. } => ErrorCode::BackendError,
            Self::RateLimit(_) | Self::RateLimitExceeded | Self::RateLimitWithRetryAfter { .. } => {
                ErrorCode::RateLimit
            }
            Self::Model(_) => ErrorCode::Provider,
            Self::ModelNotFound { .. } => ErrorCode::ModelNotFound,
            Self::ModelDeprecated { .. } => ErrorCode::ModelDeprecated,
            Self::ProviderNotFound { .. } => ErrorCode::ProviderNotFound,
            Self::ContextWindowExceeded { .. } => ErrorCode::ContextWindowExceeded,

            // Tool errors
            Self::ToolExecution { .. } => ErrorCode::ToolExecution,
            Self::UnknownTool { .. } => ErrorCode::UnknownTool,
            Self::ToolTimeout { .. } => ErrorCode::ToolTimeout,

            // Sandbox errors
            Self::Sandbox(_) => ErrorCode::Sandbox,
            Self::SandboxNotAvailable => ErrorCode::SandboxNotAvailable,
            Self::SandboxDenied { .. } => ErrorCode::SandboxDenied,

            // File system errors
            Self::Io(_) => ErrorCode::Io,
            Self::FileNotFound { .. } => ErrorCode::FileNotFound,
            Self::PermissionDenied { .. } | Self::PermissionDeniedSelinux { .. } => {
                ErrorCode::PermissionDenied
            }

            // Serialization errors
            Self::Json(_) => ErrorCode::Json,
            Self::TomlParse(_) => ErrorCode::TomlParse,

            // MCP errors
            Self::Mcp { .. } => ErrorCode::Mcp,
            Self::McpServerNotFound { .. } => ErrorCode::McpServerNotFound,
            Self::MdnsError(_) => ErrorCode::MdnsError,

            // Internal errors
            Self::Internal(_) => ErrorCode::Internal,
            Self::ChannelClosed => ErrorCode::ChannelClosed,
            Self::Cancelled => ErrorCode::Cancelled,
            Self::Snapshot(_) => ErrorCode::Snapshot,
            Self::InvalidInput(_) => ErrorCode::InvalidInput,
            Self::NotFound(_) => ErrorCode::NotFound,
            Self::Serialization(_) => ErrorCode::Serialization,
            Self::Other(_) => ErrorCode::Other,
        }
    }

    /// Format error with code for programmatic handling.
    ///
    /// Returns a string in the format: "Error [E001]: message"
    pub fn format_with_code(&self) -> String {
        format!("Error [{}]: {}", self.error_code(), self)
    }
}

impl CortexError {
    /// Create a configuration error.
    pub fn config(message: impl Into<String>) -> Self {
        Self::Config(message.into())
    }

    /// Create a model error.
    pub fn model(message: impl Into<String>) -> Self {
        Self::Model(message.into())
    }

    /// Create a sandbox error.
    pub fn sandbox(message: impl Into<String>) -> Self {
        Self::Sandbox(message.into())
    }

    /// Create an internal error.
    pub fn internal(message: impl Into<String>) -> Self {
        Self::Internal(message.into())
    }

    /// Create a tool execution error.
    pub fn tool_execution(tool: impl Into<String>, message: impl Into<String>) -> Self {
        Self::ToolExecution {
            tool: tool.into(),
            message: message.into(),
        }
    }

    /// Create an MCP error.
    pub fn mcp_error(message: impl Into<String>) -> Self {
        Self::Mcp {
            server: "unknown".into(),
            message: message.into(),
        }
    }

    /// Create an MCP error with server name.
    pub fn mcp(server: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Mcp {
            server: server.into(),
            message: message.into(),
        }
    }

    /// Create an mDNS error.
    pub fn mdns(message: impl Into<String>) -> Self {
        Self::MdnsError(message.into())
    }

    /// Create a deprecated model error with a helpful suggestion.
    pub fn model_deprecated(model: impl Into<String>, raw_error: &str) -> Self {
        let model = model.into();
        let suggestion = suggest_model_replacement(&model, raw_error);
        Self::ModelDeprecated { model, suggestion }
    }

    /// Create a proxy error. (#2758)
    pub fn proxy_error(proxy: impl Into<String>, message: impl Into<String>) -> Self {
        Self::ProxyError {
            proxy: proxy.into(),
            message: message.into(),
        }
    }

    /// Check if this error is proxy-related and enhance the message if so. (#2758)
    pub fn from_reqwest_with_proxy_check(e: reqwest::Error, endpoint: &str) -> Self {
        let err_str = e.to_string();

        // Check for proxy-related errors
        if let Some(proxy_url) = Self::detect_proxy_in_use() {
            // Check if the error indicates proxy failure
            if err_str.contains("Connection refused")
                || err_str.contains("connection refused")
                || err_str.contains("502 Bad Gateway")
                || err_str.contains("503 Service Unavailable")
                || err_str.contains("proxyconnect")
                || err_str.contains("proxy")
            {
                return Self::ProxyError {
                    proxy: proxy_url,
                    message: format!(
                        "{}. This may be a proxy configuration issue. \
                         Check your HTTPS_PROXY/HTTP_PROXY settings or try unsetting them.",
                        err_str
                    ),
                };
            }
        }

        Self::ConnectionFailed {
            endpoint: endpoint.to_string(),
            message: err_str,
        }
    }

    /// Detect if a proxy is configured via environment variables. (#2758)
    fn detect_proxy_in_use() -> Option<String> {
        std::env::var("HTTPS_PROXY")
            .ok()
            .or_else(|| std::env::var("https_proxy").ok())
            .or_else(|| std::env::var("HTTP_PROXY").ok())
            .or_else(|| std::env::var("http_proxy").ok())
    }

    /// Check if this error is retriable.
    pub fn is_retriable(&self) -> bool {
        matches!(
            self,
            Self::Network(_)
                | Self::Timeout
                | Self::RateLimitExceeded
                | Self::RateLimit(_)
                | Self::RateLimitWithRetryAfter { .. }
                | Self::ConnectionFailed { .. }
                | Self::BackendUnavailable(_)
        )
    }

    /// Get the retry-after value in seconds if this is a rate limit error with that info.
    pub fn retry_after_secs(&self) -> Option<u64> {
        match self {
            Self::RateLimitWithRetryAfter {
                retry_after_secs, ..
            } => Some(*retry_after_secs),
            _ => None,
        }
    }

    /// Check if this error indicates authentication issues.
    pub fn is_auth_error(&self) -> bool {
        matches!(
            self,
            Self::Auth(_)
                | Self::ApiKeyNotFound { .. }
                | Self::TokenExpired
                | Self::AuthenticationError { .. }
        )
    }

    /// Check if this error is due to an invalid or expired API key.
    /// Returns true for errors that indicate the user should re-authenticate.
    pub fn is_invalid_api_key(&self) -> bool {
        match self {
            Self::Auth(msg) => {
                let lower = msg.to_lowercase();
                lower.contains("invalid")
                    || lower.contains("expired")
                    || lower.contains("revoked")
                    || lower.contains("unauthorized")
                    || lower.contains("401")
            }
            Self::TokenExpired => true,
            Self::AuthenticationError { message } => {
                let lower = message.to_lowercase();
                lower.contains("invalid")
                    || lower.contains("expired")
                    || lower.contains("revoked")
                    || lower.contains("401")
            }
            Self::BackendError { message } => {
                let lower = message.to_lowercase();
                (lower.contains("401") || lower.contains("unauthorized"))
                    && (lower.contains("api") || lower.contains("key") || lower.contains("token"))
            }
            _ => false,
        }
    }

    /// Get a user-friendly error message with guidance for resolution.
    /// Provides actionable instructions when authentication fails.
    pub fn user_friendly_message(&self) -> String {
        if self.is_invalid_api_key() {
            format!(
                "{}\n\nYour API key may be invalid, expired, or revoked.\n\
                 To fix this, try one of the following:\n\
                 - Run 'cortex login' to authenticate with a new key\n\
                 - Set a valid API key via CORTEX_AUTH_TOKEN environment variable\n\
                 - Check your API key in the provider's dashboard",
                self
            )
        } else if self.is_auth_error() {
            format!(
                "{}\n\nAuthentication required. Run 'cortex login' to authenticate.",
                self
            )
        } else {
            self.to_string()
        }
    }
}

/// Suggest a replacement model for deprecated models.
fn suggest_model_replacement(model: &str, _raw_error: &str) -> String {
    // Common deprecated model replacements
    let suggestion = match model {
        // OpenAI deprecated models
        m if m.contains("gpt-3.5-turbo-0301") => "Try 'gpt-3.5-turbo' or 'gpt-4o-mini' instead.",
        m if m.contains("gpt-3.5-turbo-0613") => "Try 'gpt-3.5-turbo' or 'gpt-4o-mini' instead.",
        m if m.contains("gpt-4-0314") => "Try 'gpt-4' or 'gpt-4-turbo' instead.",
        m if m.contains("gpt-4-0613") => "Try 'gpt-4' or 'gpt-4-turbo' instead.",
        m if m.contains("gpt-4-32k") => "Try 'gpt-4-turbo' (128K context) instead.",
        m if m.contains("text-davinci") => "Try 'gpt-3.5-turbo' or 'gpt-4o-mini' instead.",
        m if m.contains("code-davinci") => "Try 'gpt-4' or 'gpt-4-turbo' instead.",
        // Anthropic deprecated models
        m if m.contains("claude-instant") => "Try 'claude-3-haiku' instead.",
        m if m.contains("claude-2.0") => "Try 'claude-3-sonnet' or 'claude-3-opus' instead.",
        m if m.contains("claude-2.1") => "Try 'claude-3-sonnet' or 'claude-3-opus' instead.",
        // Generic suggestion
        _ => "Run 'cortex models list' to see available models.",
    };

    format!(
        "{} {}",
        suggestion, "Run 'cortex models list' for all available models."
    )
}

/// Check if an API error message indicates a deprecated model.
pub fn is_deprecated_model_error(error_message: &str) -> bool {
    let lower = error_message.to_lowercase();
    lower.contains("deprecated")
        || lower.contains("decommissioned")
        || lower.contains("no longer available")
        || lower.contains("model has been removed")
        || lower.contains("model is retired")
        || (lower.contains("model") && lower.contains("not found") && lower.contains("has been"))
}

/// Check if SELinux is enabled and enforcing on the system.
#[cfg(target_os = "linux")]
pub fn is_selinux_enforcing() -> bool {
    // Check /sys/fs/selinux/enforce (reads "1" if enforcing)
    if let Ok(content) = std::fs::read_to_string("/sys/fs/selinux/enforce") {
        return content.trim() == "1";
    }
    // Alternative: check getenforce command
    if let Ok(output) = std::process::Command::new("getenforce").output() {
        if let Ok(status) = String::from_utf8(output.stdout) {
            return status.trim().eq_ignore_ascii_case("enforcing");
        }
    }
    false
}

#[cfg(not(target_os = "linux"))]
pub fn is_selinux_enforcing() -> bool {
    false
}

/// Create a permission denied error with SELinux hint if applicable.
pub fn permission_denied_with_selinux_check(path: PathBuf) -> CortexError {
    if is_selinux_enforcing() {
        CortexError::PermissionDeniedSelinux {
            path: path.clone(),
            hint: format!(
                "SELinux may be blocking access. Check 'ausearch -m avc -ts recent' for denials. \
                 Try 'restorecon -Rv {}' to fix SELinux contexts.",
                path.display()
            ),
        }
    } else {
        CortexError::PermissionDenied { path }
    }
}

/// Convert protocol error info to CortexError.
impl From<cortex_protocol::CortexErrorInfo> for CortexError {
    fn from(info: cortex_protocol::CortexErrorInfo) -> Self {
        match info {
            cortex_protocol::CortexErrorInfo::ContextWindowExceeded => {
                Self::ContextWindowExceeded { used: 0, limit: 0 }
            }
            cortex_protocol::CortexErrorInfo::UsageLimitExceeded => Self::RateLimitExceeded,
            cortex_protocol::CortexErrorInfo::Unauthorized => Self::Auth("Unauthorized".into()),
            cortex_protocol::CortexErrorInfo::SandboxError => Self::Sandbox("Sandbox error".into()),
            _ => Self::Internal("Unknown error".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_display() {
        let err = CortexError::config("Missing API key");
        assert_eq!(err.to_string(), "Configuration error: Missing API key");
    }

    #[test]
    fn test_error_retriable() {
        assert!(CortexError::RateLimitExceeded.is_retriable());
        assert!(!CortexError::config("test").is_retriable());
    }

    #[test]
    fn test_error_auth() {
        assert!(CortexError::TokenExpired.is_auth_error());
        assert!(!CortexError::model("test").is_auth_error());
    }

    #[test]
    fn test_error_codes() {
        // Test configuration error codes
        let err = CortexError::config("test");
        assert_eq!(err.error_code(), ErrorCode::Config);
        assert_eq!(err.error_code().as_str(), "E001");

        // Test authentication error codes
        let err = CortexError::TokenExpired;
        assert_eq!(err.error_code(), ErrorCode::TokenExpired);
        assert_eq!(err.error_code().as_str(), "E102");

        // Test network error codes
        let err = CortexError::Timeout;
        assert_eq!(err.error_code(), ErrorCode::Timeout);
        assert_eq!(err.error_code().as_str(), "E203");

        // Test sandbox error codes
        let err = CortexError::SandboxNotAvailable;
        assert_eq!(err.error_code(), ErrorCode::SandboxNotAvailable);
        assert_eq!(err.error_code().as_str(), "E501");
    }

    #[test]
    fn test_error_code_formatting() {
        let err = CortexError::config("Missing key");
        let formatted = err.format_with_code();
        assert!(formatted.starts_with("Error [E001]:"));
        assert!(formatted.contains("Missing key"));
    }

    #[test]
    fn test_error_code_category() {
        assert_eq!(ErrorCode::Config.category(), "Configuration");
        assert_eq!(ErrorCode::Auth.category(), "Authentication");
        assert_eq!(ErrorCode::Network.category(), "Network");
        assert_eq!(ErrorCode::Sandbox.category(), "Sandbox");
        assert_eq!(ErrorCode::Mcp.category(), "MCP");
        assert_eq!(ErrorCode::Internal.category(), "Internal");
    }
}
