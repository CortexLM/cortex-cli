//! Authentication error types for Cortex CLI.
//!
//! This module provides structured error handling for authentication
//! operations including login, token refresh, and credential storage.

use std::fmt;

/// Kind of authentication error that occurred.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthErrorKind {
    /// Access token has expired and needs refresh.
    TokenExpired,
    /// Refresh token has expired, full re-authentication required.
    RefreshTokenExhausted,
    /// Token has been revoked by the server.
    TokenRevoked,
    /// No refresh token available for token refresh.
    NoRefreshToken,
    /// No credentials found (user not logged in).
    NotAuthenticated,
    /// Network error during authentication.
    Network(String),
    /// Invalid response from auth server.
    InvalidResponse(String),
    /// Configuration error (invalid issuer, client_id, etc.).
    Configuration(String),
    /// Keyring/credential storage error.
    Storage(String),
    /// OAuth protocol error.
    OAuthError {
        error: String,
        description: String,
    },
    /// CSRF/state mismatch error.
    StateMismatch,
    /// User cancelled authentication.
    Cancelled,
    /// Authentication timeout.
    Timeout,
    /// Invalid credentials provided.
    InvalidCredentials,
    /// Rate limited by auth server.
    RateLimited {
        retry_after: Option<u64>,
    },
    /// Unknown or internal error.
    Internal(String),
}

impl fmt::Display for AuthErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AuthErrorKind::TokenExpired => write!(f, "Access token expired"),
            AuthErrorKind::RefreshTokenExhausted => {
                write!(f, "Refresh token exhausted, please login again")
            }
            AuthErrorKind::TokenRevoked => write!(f, "Token has been revoked"),
            AuthErrorKind::NoRefreshToken => write!(f, "No refresh token available"),
            AuthErrorKind::NotAuthenticated => write!(f, "Not authenticated"),
            AuthErrorKind::Network(msg) => write!(f, "Network error: {}", msg),
            AuthErrorKind::InvalidResponse(msg) => write!(f, "Invalid response: {}", msg),
            AuthErrorKind::Configuration(msg) => write!(f, "Configuration error: {}", msg),
            AuthErrorKind::Storage(msg) => write!(f, "Credential storage error: {}", msg),
            AuthErrorKind::OAuthError { error, description } => {
                write!(f, "OAuth error: {} - {}", error, description)
            }
            AuthErrorKind::StateMismatch => write!(f, "Security error: state mismatch"),
            AuthErrorKind::Cancelled => write!(f, "Authentication cancelled"),
            AuthErrorKind::Timeout => write!(f, "Authentication timed out"),
            AuthErrorKind::InvalidCredentials => write!(f, "Invalid credentials"),
            AuthErrorKind::RateLimited { retry_after } => {
                if let Some(secs) = retry_after {
                    write!(f, "Rate limited, retry after {} seconds", secs)
                } else {
                    write!(f, "Rate limited")
                }
            }
            AuthErrorKind::Internal(msg) => write!(f, "Internal error: {}", msg),
        }
    }
}

/// Authentication error with context.
#[derive(Debug)]
pub struct AuthError {
    /// The kind of error that occurred.
    pub kind: AuthErrorKind,
    /// Optional source error.
    source: Option<Box<dyn std::error::Error + Send + Sync>>,
}

impl AuthError {
    /// Create a new authentication error.
    pub fn new(kind: AuthErrorKind) -> Self {
        Self { kind, source: None }
    }

    /// Create an error with a source cause.
    pub fn with_source<E>(kind: AuthErrorKind, source: E) -> Self
    where
        E: std::error::Error + Send + Sync + 'static,
    {
        Self {
            kind,
            source: Some(Box::new(source)),
        }
    }

    /// Get the error kind.
    pub fn kind(&self) -> &AuthErrorKind {
        &self.kind
    }

    /// Check if this error is recoverable (can retry or refresh).
    pub fn is_recoverable(&self) -> bool {
        matches!(
            self.kind,
            AuthErrorKind::TokenExpired
                | AuthErrorKind::Network(_)
                | AuthErrorKind::Timeout
                | AuthErrorKind::RateLimited { .. }
        )
    }

    /// Check if this error requires re-authentication.
    pub fn requires_reauth(&self) -> bool {
        matches!(
            self.kind,
            AuthErrorKind::RefreshTokenExhausted
                | AuthErrorKind::TokenRevoked
                | AuthErrorKind::NotAuthenticated
                | AuthErrorKind::NoRefreshToken
                | AuthErrorKind::InvalidCredentials
        )
    }

    /// Create a network error.
    pub fn network(msg: impl Into<String>) -> Self {
        Self::new(AuthErrorKind::Network(msg.into()))
    }

    /// Create a storage error.
    pub fn storage(msg: impl Into<String>) -> Self {
        Self::new(AuthErrorKind::Storage(msg.into()))
    }

    /// Create a configuration error.
    pub fn config(msg: impl Into<String>) -> Self {
        Self::new(AuthErrorKind::Configuration(msg.into()))
    }

    /// Create an OAuth error.
    pub fn oauth(error: impl Into<String>, description: impl Into<String>) -> Self {
        Self::new(AuthErrorKind::OAuthError {
            error: error.into(),
            description: description.into(),
        })
    }

    /// Create an internal error.
    pub fn internal(msg: impl Into<String>) -> Self {
        Self::new(AuthErrorKind::Internal(msg.into()))
    }
}

impl fmt::Display for AuthError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.kind)
    }
}

impl std::error::Error for AuthError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.source
            .as_ref()
            .map(|e| e.as_ref() as &(dyn std::error::Error + 'static))
    }
}

// Convenience conversions from common error types

impl From<std::io::Error> for AuthError {
    fn from(err: std::io::Error) -> Self {
        match err.kind() {
            std::io::ErrorKind::NotFound => AuthError::new(AuthErrorKind::NotAuthenticated),
            std::io::ErrorKind::PermissionDenied => {
                AuthError::storage("Permission denied accessing credentials")
            }
            std::io::ErrorKind::TimedOut => AuthError::new(AuthErrorKind::Timeout),
            _ => AuthError::with_source(AuthErrorKind::Internal(err.to_string()), err),
        }
    }
}

impl From<reqwest::Error> for AuthError {
    fn from(err: reqwest::Error) -> Self {
        if err.is_timeout() {
            AuthError::new(AuthErrorKind::Timeout)
        } else if err.is_connect() {
            AuthError::network("Failed to connect to auth server")
        } else {
            AuthError::network(err.to_string())
        }
    }
}

impl From<serde_json::Error> for AuthError {
    fn from(err: serde_json::Error) -> Self {
        AuthError::new(AuthErrorKind::InvalidResponse(err.to_string()))
    }
}

impl From<AuthErrorKind> for AuthError {
    fn from(kind: AuthErrorKind) -> Self {
        AuthError::new(kind)
    }
}

/// Result type alias for authentication operations.
pub type AuthResult<T> = Result<T, AuthError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_kind_display() {
        assert_eq!(
            format!("{}", AuthErrorKind::TokenExpired),
            "Access token expired"
        );
        assert_eq!(
            format!("{}", AuthErrorKind::Network("timeout".to_string())),
            "Network error: timeout"
        );
    }

    #[test]
    fn test_error_is_recoverable() {
        assert!(AuthError::new(AuthErrorKind::TokenExpired).is_recoverable());
        assert!(AuthError::new(AuthErrorKind::Network("err".to_string())).is_recoverable());
        assert!(!AuthError::new(AuthErrorKind::TokenRevoked).is_recoverable());
        assert!(!AuthError::new(AuthErrorKind::InvalidCredentials).is_recoverable());
    }

    #[test]
    fn test_error_requires_reauth() {
        assert!(AuthError::new(AuthErrorKind::RefreshTokenExhausted).requires_reauth());
        assert!(AuthError::new(AuthErrorKind::TokenRevoked).requires_reauth());
        assert!(!AuthError::new(AuthErrorKind::TokenExpired).requires_reauth());
        assert!(!AuthError::new(AuthErrorKind::Timeout).requires_reauth());
    }

    #[test]
    fn test_error_constructors() {
        let err = AuthError::network("connection failed");
        assert!(matches!(err.kind, AuthErrorKind::Network(_)));

        let err = AuthError::storage("keyring unavailable");
        assert!(matches!(err.kind, AuthErrorKind::Storage(_)));

        let err = AuthError::oauth("invalid_grant", "token expired");
        assert!(matches!(err.kind, AuthErrorKind::OAuthError { .. }));
    }

    #[test]
    fn test_rate_limited_display() {
        let err = AuthErrorKind::RateLimited { retry_after: Some(30) };
        assert_eq!(format!("{}", err), "Rate limited, retry after 30 seconds");

        let err = AuthErrorKind::RateLimited { retry_after: None };
        assert_eq!(format!("{}", err), "Rate limited");
    }
}
