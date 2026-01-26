//! Token auto-refresh functionality for Cortex CLI authentication.
//!
//! This module provides automatic token refresh capabilities to maintain
//! seamless authentication without requiring manual re-login.
//!
//! SECURITY CONSIDERATIONS:
//! - Refresh tokens are stored securely in the OS keyring
//! - Failed refresh attempts are logged but don't expose token data
//! - Exponential backoff is used for retry logic
//! - Token rotation is handled automatically

use std::time::{Duration, SystemTime};

use crate::SecureAuthData;
use crate::error::{AuthError, AuthErrorKind};

/// Configuration for token refresh behavior.
#[derive(Debug, Clone)]
pub struct TokenRefreshConfig {
    /// Time before expiration to trigger refresh.
    /// Default: 5 minutes before expiration.
    pub refresh_threshold: Duration,
    /// Maximum number of retry attempts.
    /// Default: 3 retries.
    pub max_retries: u32,
    /// Base delay between retry attempts (exponential backoff).
    /// Default: 1 second.
    pub retry_base_delay: Duration,
}

impl Default for TokenRefreshConfig {
    fn default() -> Self {
        Self {
            refresh_threshold: Duration::from_secs(5 * 60), // 5 minutes
            max_retries: 3,
            retry_base_delay: Duration::from_secs(1),
        }
    }
}

impl TokenRefreshConfig {
    /// Create a new token refresh configuration.
    pub fn new(refresh_threshold: Duration, max_retries: u32) -> Self {
        Self {
            refresh_threshold,
            max_retries,
            retry_base_delay: Duration::from_secs(1),
        }
    }

    /// Set the retry base delay for exponential backoff.
    pub fn with_retry_delay(mut self, delay: Duration) -> Self {
        self.retry_base_delay = delay;
        self
    }
}

/// Result of a token refresh attempt.
pub enum RefreshResult {
    /// Token was successfully refreshed with new auth data.
    Success(SecureAuthData),
    /// Token is still valid, no refresh needed.
    NotNeeded,
    /// Token refresh failed with specific error.
    Failed(RefreshError),
}

/// Errors that can occur during token refresh.
#[derive(Debug, Clone)]
pub enum RefreshError {
    /// Access token is expired but can be refreshed.
    Expired,
    /// Refresh token has expired, re-authentication required.
    Exhausted,
    /// Token has been revoked by the server.
    Revoked,
    /// Network error during refresh attempt.
    Network(String),
    /// Invalid response from the token endpoint.
    InvalidResponse(String),
    /// No refresh token available.
    NoRefreshToken,
    /// Configuration error.
    ConfigError(String),
}

impl std::fmt::Display for RefreshError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RefreshError::Expired => write!(f, "Access token expired"),
            RefreshError::Exhausted => {
                write!(f, "Refresh token exhausted, re-authentication required")
            }
            RefreshError::Revoked => write!(f, "Token has been revoked"),
            RefreshError::Network(msg) => write!(f, "Network error: {}", msg),
            RefreshError::InvalidResponse(msg) => write!(f, "Invalid response: {}", msg),
            RefreshError::NoRefreshToken => write!(f, "No refresh token available"),
            RefreshError::ConfigError(msg) => write!(f, "Configuration error: {}", msg),
        }
    }
}

impl std::error::Error for RefreshError {}

impl From<RefreshError> for AuthError {
    fn from(err: RefreshError) -> Self {
        match err {
            RefreshError::Expired => AuthError::new(AuthErrorKind::TokenExpired),
            RefreshError::Exhausted => AuthError::new(AuthErrorKind::RefreshTokenExhausted),
            RefreshError::Revoked => AuthError::new(AuthErrorKind::TokenRevoked),
            RefreshError::Network(msg) => AuthError::new(AuthErrorKind::Network(msg)),
            RefreshError::InvalidResponse(msg) => {
                AuthError::new(AuthErrorKind::InvalidResponse(msg))
            }
            RefreshError::NoRefreshToken => AuthError::new(AuthErrorKind::NoRefreshToken),
            RefreshError::ConfigError(msg) => AuthError::new(AuthErrorKind::Configuration(msg)),
        }
    }
}

/// Check if a token should be refreshed based on the threshold.
///
/// Returns `true` if:
/// - The token has no expiration time set (assumes expired)
/// - The token is already expired
/// - The token will expire within the threshold duration
///
/// # Arguments
/// * `auth_data` - The authentication data containing expiration info
/// * `threshold` - Duration before expiration to trigger refresh
///
/// # Example
/// ```ignore
/// use std::time::Duration;
/// let should_refresh = should_refresh(&auth_data, Duration::from_secs(300));
/// ```
pub fn should_refresh(auth_data: &SecureAuthData, threshold: Duration) -> bool {
    let Some(expires_at) = auth_data.expires_at else {
        // No expiration set, assume we should refresh to be safe
        return true;
    };

    let now = chrono::Utc::now().timestamp();
    let threshold_secs = threshold.as_secs() as i64;

    // Refresh if current time + threshold >= expiration time
    now + threshold_secs >= expires_at
}

/// Check if the token needs refresh using default threshold.
pub fn needs_refresh(auth_data: &SecureAuthData) -> bool {
    should_refresh(auth_data, TokenRefreshConfig::default().refresh_threshold)
}

/// Attempt to refresh the authentication token.
///
/// This function will:
/// 1. Check if refresh is needed
/// 2. Validate refresh token availability
/// 3. Call the token endpoint to get new tokens
/// 4. Return the new auth data or an error
///
/// # Arguments
/// * `auth_data` - Current authentication data with refresh token
/// * `config` - Refresh configuration (threshold, retries, etc.)
/// * `issuer` - OAuth issuer URL
/// * `client_id` - OAuth client ID
///
/// # Returns
/// * `RefreshResult::Success` - New tokens obtained
/// * `RefreshResult::NotNeeded` - Token is still valid
/// * `RefreshResult::Failed` - Refresh failed with error
pub async fn try_refresh_token(
    auth_data: &SecureAuthData,
    config: &TokenRefreshConfig,
    issuer: &str,
    client_id: &str,
) -> RefreshResult {
    // Check if refresh is actually needed
    if !should_refresh(auth_data, config.refresh_threshold) {
        return RefreshResult::NotNeeded;
    }

    // Get the refresh token
    let refresh_token = match auth_data.get_refresh_token() {
        Some(token) => token,
        None => return RefreshResult::Failed(RefreshError::NoRefreshToken),
    };

    // Attempt refresh with retries
    let mut last_error = RefreshError::Network("No attempts made".to_string());

    for attempt in 0..config.max_retries {
        if attempt > 0 {
            // Exponential backoff
            let delay = config.retry_base_delay * 2u32.pow(attempt - 1);
            tokio::time::sleep(delay).await;
        }

        match perform_token_refresh(issuer, client_id, refresh_token).await {
            Ok(new_auth) => {
                tracing::info!("Token refresh successful on attempt {}", attempt + 1);
                return RefreshResult::Success(new_auth);
            }
            Err(err) => {
                tracing::warn!("Token refresh attempt {} failed: {}", attempt + 1, err);
                last_error = err;

                // Don't retry for certain error types
                match &last_error {
                    RefreshError::Revoked
                    | RefreshError::Exhausted
                    | RefreshError::NoRefreshToken => {
                        break;
                    }
                    _ => continue,
                }
            }
        }
    }

    RefreshResult::Failed(last_error)
}

/// Perform the actual token refresh HTTP request.
async fn perform_token_refresh(
    issuer: &str,
    client_id: &str,
    refresh_token: &str,
) -> Result<SecureAuthData, RefreshError> {
    #[derive(serde::Deserialize)]
    struct TokenResponse {
        access_token: String,
        refresh_token: Option<String>,
        expires_in: Option<u64>,
        token_type: Option<String>,
        #[serde(default)]
        error: Option<String>,
        #[serde(default)]
        error_description: Option<String>,
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| RefreshError::Network(e.to_string()))?;

    let token_url = format!("{}/oauth/token", issuer);

    let response = client
        .post(&token_url)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(format!(
            "grant_type=refresh_token&client_id={}&refresh_token={}",
            urlencoding::encode(client_id),
            urlencoding::encode(refresh_token)
        ))
        .send()
        .await
        .map_err(|e| RefreshError::Network(e.to_string()))?;

    let status = response.status();

    if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN {
        // Check if token was revoked or refresh token expired
        let body = response.text().await.unwrap_or_default();
        if body.contains("invalid_grant") || body.contains("expired") {
            return Err(RefreshError::Exhausted);
        }
        if body.contains("revoked") {
            return Err(RefreshError::Revoked);
        }
        return Err(RefreshError::Exhausted);
    }

    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        return Err(RefreshError::InvalidResponse(format!(
            "Token endpoint returned {}: {}",
            status, body
        )));
    }

    let token: TokenResponse = response
        .json()
        .await
        .map_err(|e| RefreshError::InvalidResponse(e.to_string()))?;

    // Check for error in response body
    if let Some(error) = token.error {
        let desc = token.error_description.unwrap_or_default();
        if error == "invalid_grant" {
            return Err(RefreshError::Exhausted);
        }
        return Err(RefreshError::InvalidResponse(format!(
            "{}: {}",
            error, desc
        )));
    }

    // Calculate new expiration time
    let expires_at = token
        .expires_in
        .map(|secs| chrono::Utc::now().timestamp() + secs as i64);

    // Use new refresh token if provided, otherwise keep the old one
    let new_refresh_token = token
        .refresh_token
        .unwrap_or_else(|| refresh_token.to_string());

    Ok(SecureAuthData::with_oauth(
        token.access_token,
        Some(new_refresh_token),
        expires_at,
    ))
}

/// Calculate time remaining until token expiration.
///
/// Returns `None` if:
/// - Token has no expiration set
/// - Token is already expired
pub fn time_until_expiration(auth_data: &SecureAuthData) -> Option<Duration> {
    let expires_at = auth_data.expires_at?;
    let now = chrono::Utc::now().timestamp();

    if now >= expires_at {
        return None; // Already expired
    }

    let remaining_secs = (expires_at - now) as u64;
    Some(Duration::from_secs(remaining_secs))
}

/// Check if the token is currently valid (not expired).
pub fn is_token_valid(auth_data: &SecureAuthData) -> bool {
    time_until_expiration(auth_data).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = TokenRefreshConfig::default();
        assert_eq!(config.refresh_threshold, Duration::from_secs(300));
        assert_eq!(config.max_retries, 3);
    }

    #[test]
    fn test_should_refresh_no_expiration() {
        let auth = SecureAuthData::with_oauth("token".to_string(), None, None);
        assert!(should_refresh(&auth, Duration::from_secs(60)));
    }

    #[test]
    fn test_should_refresh_expired() {
        let past = chrono::Utc::now().timestamp() - 3600; // 1 hour ago
        let auth = SecureAuthData::with_oauth("token".to_string(), None, Some(past));
        assert!(should_refresh(&auth, Duration::from_secs(60)));
    }

    #[test]
    fn test_should_refresh_within_threshold() {
        let soon = chrono::Utc::now().timestamp() + 120; // 2 minutes from now
        let auth = SecureAuthData::with_oauth("token".to_string(), None, Some(soon));
        // With 5 minute threshold, should refresh
        assert!(should_refresh(&auth, Duration::from_secs(300)));
    }

    #[test]
    fn test_should_not_refresh_plenty_of_time() {
        let later = chrono::Utc::now().timestamp() + 3600; // 1 hour from now
        let auth = SecureAuthData::with_oauth("token".to_string(), None, Some(later));
        // With 5 minute threshold, should NOT refresh
        assert!(!should_refresh(&auth, Duration::from_secs(300)));
    }

    #[test]
    fn test_refresh_error_display() {
        assert_eq!(format!("{}", RefreshError::Expired), "Access token expired");
        assert_eq!(
            format!("{}", RefreshError::Network("timeout".to_string())),
            "Network error: timeout"
        );
    }

    #[test]
    fn test_time_until_expiration_valid() {
        let later = chrono::Utc::now().timestamp() + 3600;
        let auth = SecureAuthData::with_oauth("token".to_string(), None, Some(later));
        let remaining = time_until_expiration(&auth);
        assert!(remaining.is_some());
        assert!(remaining.unwrap().as_secs() > 3500);
    }

    #[test]
    fn test_time_until_expiration_expired() {
        let past = chrono::Utc::now().timestamp() - 60;
        let auth = SecureAuthData::with_oauth("token".to_string(), None, Some(past));
        assert!(time_until_expiration(&auth).is_none());
    }
}
