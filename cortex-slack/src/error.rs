//! Error types for Slack integration.
//!
//! Provides comprehensive error handling for all Slack operations with
//! proper categorization for retry logic and user-facing messages.

use thiserror::Error;

/// Result type for Slack operations.
pub type SlackResult<T> = std::result::Result<T, SlackError>;

/// Error types for Slack integration.
#[derive(Error, Debug)]
pub enum SlackError {
    // ============================================
    // Authentication Errors
    // ============================================
    /// OAuth flow not started or expired.
    #[error("OAuth flow not initialized. Run 'cortex slack login' first.")]
    OAuthNotInitialized,

    /// OAuth authorization was denied by user.
    #[error("OAuth authorization denied by user")]
    OAuthDenied,

    /// OAuth flow timed out waiting for user authorization.
    #[error("OAuth authorization timed out after {0} seconds")]
    OAuthTimeout(u64),

    /// Device code expired before authorization completed.
    #[error("Device code expired. Please restart the login process.")]
    DeviceCodeExpired,

    /// Invalid or expired access token.
    #[error("Access token is invalid or expired")]
    TokenExpired,

    /// Token refresh failed.
    #[error("Failed to refresh access token: {0}")]
    TokenRefreshFailed(String),

    /// No valid tokens available.
    #[error("No valid Slack tokens found. Run 'cortex slack login' to authenticate.")]
    NoTokens,

    // ============================================
    // Configuration Errors
    // ============================================
    /// Missing required configuration.
    #[error("Missing required configuration: {0}")]
    ConfigMissing(String),

    /// Invalid configuration value.
    #[error("Invalid configuration value for {key}: {reason}")]
    ConfigInvalid { key: String, reason: String },

    /// Environment variable not set.
    #[error("Environment variable {0} not set")]
    EnvVarMissing(String),

    // ============================================
    // API Errors
    // ============================================
    /// Slack API returned an error response.
    #[error("Slack API error: {code} - {message}")]
    ApiError { code: String, message: String },

    /// Rate limited by Slack API.
    #[error("Rate limited by Slack API. Retry after {retry_after} seconds.")]
    RateLimited { retry_after: u64 },

    /// Slack API request failed.
    #[error("Slack API request failed: {0}")]
    RequestFailed(String),

    /// Invalid API response.
    #[error("Invalid API response: {0}")]
    InvalidResponse(String),

    // ============================================
    // Validation Errors
    // ============================================
    /// Request signature validation failed.
    #[error("Request signature validation failed")]
    InvalidSignature,

    /// Request timestamp is too old (replay attack protection).
    #[error("Request timestamp is too old (possible replay attack)")]
    TimestampTooOld,

    /// Invalid payload format.
    #[error("Invalid payload: {0}")]
    InvalidPayload(String),

    /// Missing required field in payload.
    #[error("Missing required field in payload: {0}")]
    MissingField(String),

    // ============================================
    // Network Errors
    // ============================================
    /// Network connection failed.
    #[error("Network connection failed: {0}")]
    NetworkError(String),

    /// Connection timed out.
    #[error("Connection timed out after {0} seconds")]
    ConnectionTimeout(u64),

    /// WebSocket connection error.
    #[error("WebSocket connection error: {0}")]
    WebSocketError(String),

    // ============================================
    // Storage Errors
    // ============================================
    /// Failed to store credentials.
    #[error("Failed to store credentials: {0}")]
    StorageError(String),

    /// Failed to load credentials.
    #[error("Failed to load credentials: {0}")]
    LoadError(String),

    /// Keyring access denied.
    #[error("Keyring access denied. Check system permissions.")]
    KeyringAccessDenied,

    // ============================================
    // Bot Errors
    // ============================================
    /// Bot is not connected.
    #[error("Bot is not connected to Slack")]
    BotNotConnected,

    /// Failed to send message.
    #[error("Failed to send message: {0}")]
    SendMessageFailed(String),

    /// Channel not found.
    #[error("Channel not found: {0}")]
    ChannelNotFound(String),

    /// User not found.
    #[error("User not found: {0}")]
    UserNotFound(String),

    // ============================================
    // Internal Errors
    // ============================================
    /// Internal error (bug).
    #[error("Internal error: {0}")]
    Internal(String),

    /// Serialization error.
    #[error("Serialization error: {0}")]
    SerializationError(String),

    /// Deserialization error.
    #[error("Deserialization error: {0}")]
    DeserializationError(String),
}

impl SlackError {
    /// Check if this error is retryable.
    ///
    /// Retryable errors include network issues and rate limiting.
    pub fn is_retryable(&self) -> bool {
        matches!(
            self,
            SlackError::NetworkError(_)
                | SlackError::ConnectionTimeout(_)
                | SlackError::RateLimited { .. }
                | SlackError::WebSocketError(_)
        )
    }

    /// Check if this error indicates authentication is needed.
    pub fn needs_reauth(&self) -> bool {
        matches!(
            self,
            SlackError::TokenExpired
                | SlackError::NoTokens
                | SlackError::OAuthNotInitialized
                | SlackError::TokenRefreshFailed(_)
        )
    }

    /// Get the retry delay for retryable errors.
    ///
    /// Returns None if the error is not retryable.
    pub fn retry_delay_secs(&self) -> Option<u64> {
        match self {
            SlackError::RateLimited { retry_after } => Some(*retry_after),
            SlackError::NetworkError(_) | SlackError::WebSocketError(_) => Some(5),
            SlackError::ConnectionTimeout(_) => Some(10),
            _ => None,
        }
    }

    /// Get a user-friendly error message.
    pub fn user_message(&self) -> String {
        match self {
            SlackError::NoTokens | SlackError::OAuthNotInitialized => {
                "Not authenticated with Slack. Run 'cortex slack login' to connect.".to_string()
            }
            SlackError::TokenExpired => {
                "Slack session expired. Run 'cortex slack login' to reconnect.".to_string()
            }
            SlackError::RateLimited { retry_after } => {
                format!("Slack rate limit hit. Please wait {} seconds.", retry_after)
            }
            SlackError::NetworkError(_) => {
                "Network error connecting to Slack. Check your internet connection.".to_string()
            }
            _ => self.to_string(),
        }
    }
}

// Implement conversions from common error types

impl From<reqwest::Error> for SlackError {
    fn from(err: reqwest::Error) -> Self {
        if err.is_timeout() {
            SlackError::ConnectionTimeout(30)
        } else if err.is_connect() {
            SlackError::NetworkError(err.to_string())
        } else {
            SlackError::RequestFailed(err.to_string())
        }
    }
}

impl From<serde_json::Error> for SlackError {
    fn from(err: serde_json::Error) -> Self {
        SlackError::DeserializationError(err.to_string())
    }
}

impl From<std::io::Error> for SlackError {
    fn from(err: std::io::Error) -> Self {
        SlackError::Internal(err.to_string())
    }
}

impl From<cortex_keyring_store::KeyringError> for SlackError {
    fn from(err: cortex_keyring_store::KeyringError) -> Self {
        match err {
            cortex_keyring_store::KeyringError::AccessDenied(_) => SlackError::KeyringAccessDenied,
            cortex_keyring_store::KeyringError::NotFound(_) => SlackError::NoTokens,
            _ => SlackError::StorageError(err.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_retryable() {
        assert!(SlackError::NetworkError("test".into()).is_retryable());
        assert!(SlackError::RateLimited { retry_after: 5 }.is_retryable());
        assert!(SlackError::ConnectionTimeout(30).is_retryable());
        assert!(!SlackError::NoTokens.is_retryable());
        assert!(!SlackError::InvalidSignature.is_retryable());
    }

    #[test]
    fn test_needs_reauth() {
        assert!(SlackError::TokenExpired.needs_reauth());
        assert!(SlackError::NoTokens.needs_reauth());
        assert!(!SlackError::NetworkError("test".into()).needs_reauth());
    }

    #[test]
    fn test_retry_delay() {
        assert_eq!(
            SlackError::RateLimited { retry_after: 10 }.retry_delay_secs(),
            Some(10)
        );
        assert_eq!(
            SlackError::NetworkError("test".into()).retry_delay_secs(),
            Some(5)
        );
        assert_eq!(SlackError::NoTokens.retry_delay_secs(), None);
    }

    #[test]
    fn test_user_message() {
        let msg = SlackError::NoTokens.user_message();
        assert!(msg.contains("cortex slack login"));
    }
}
