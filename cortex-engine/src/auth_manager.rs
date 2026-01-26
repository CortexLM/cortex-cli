//! Centralized Authentication Manager for Cortex CLI.
//!
//! This module provides a singleton-based authentication manager that handles:
//! - Token caching with automatic refresh
//! - Keyring-based secure credential storage
//! - Thread-safe authentication state management
//!
//! # Architecture
//!
//! The `AuthManager` serves as the single source of truth for authentication
//! state across the entire Cortex CLI application. It integrates with:
//! - `cortex-keyring-store` for secure OS-native credential storage
//! - Token refresh mechanisms for OAuth-based authentication
//!
//! # Example
//!
//! ```ignore
//! use cortex_engine::auth_manager::{get_auth_manager, init_auth_manager, AuthManagerConfig};
//!
//! // Initialize once at startup
//! let config = AuthManagerConfig::default();
//! init_auth_manager(config).await?;
//!
//! // Get auth token anywhere in the application
//! let manager = get_auth_manager();
//! let token = manager.auth().await?;
//! ```

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use cortex_keyring_store::{CredentialsStoreMode, DefaultKeyringStore, KeyringStore};
use once_cell::sync::OnceCell;
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use tokio::sync::RwLock;
use tracing::{debug, error, info, trace, warn};

/// Default service name for keyring entries.
const KEYRING_SERVICE: &str = "Cortex-cli";

/// Default token refresh threshold in seconds.
const DEFAULT_REFRESH_THRESHOLD_SECS: u64 = 300; // 5 minutes

/// Default token TTL in seconds.
const DEFAULT_TOKEN_TTL_SECS: u64 = 3600; // 1 hour

/// Errors that can occur during authentication operations.
#[derive(Debug, Error)]
pub enum AuthError {
    /// No authentication credentials found.
    #[error("No authentication credentials found")]
    NotAuthenticated,

    /// Token has expired and cannot be refreshed.
    #[error("Authentication token expired")]
    TokenExpired,

    /// Failed to refresh token.
    #[error("Failed to refresh token: {0}")]
    RefreshFailed(String),

    /// Keyring access error.
    #[error("Keyring error: {0}")]
    KeyringError(String),

    /// Configuration error.
    #[error("Configuration error: {0}")]
    ConfigError(String),

    /// IO error.
    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),

    /// Token parse error.
    #[error("Failed to parse token: {0}")]
    ParseError(String),

    /// Auth manager not initialized.
    #[error("Auth manager not initialized. Call init_auth_manager() first.")]
    NotInitialized,

    /// Internal error.
    #[error("Internal error: {0}")]
    Internal(String),
}

/// Result type for authentication operations.
pub type AuthResult<T> = Result<T, AuthError>;

/// Authentication token with metadata.
#[derive(Debug, Clone)]
pub struct AuthToken {
    /// The access token value (protected).
    access_token: SecretString,
    /// Token type (usually "Bearer").
    token_type: String,
    /// Expiration timestamp (Unix seconds).
    expires_at: Option<u64>,
    /// Refresh token if available (protected).
    refresh_token: Option<SecretString>,
    /// Provider/issuer.
    provider: String,
    /// Scopes granted.
    scopes: Vec<String>,
}

impl AuthToken {
    /// Create a new auth token.
    pub fn new(
        access_token: impl Into<String>,
        token_type: impl Into<String>,
        provider: impl Into<String>,
    ) -> Self {
        Self {
            access_token: SecretString::from(access_token.into()),
            token_type: token_type.into(),
            expires_at: None,
            refresh_token: None,
            provider: provider.into(),
            scopes: Vec::new(),
        }
    }

    /// Create a token with expiration.
    pub fn with_expiry(mut self, expires_at: u64) -> Self {
        self.expires_at = Some(expires_at);
        self
    }

    /// Create a token with refresh token.
    pub fn with_refresh_token(mut self, refresh_token: impl Into<String>) -> Self {
        self.refresh_token = Some(SecretString::from(refresh_token.into()));
        self
    }

    /// Create a token with scopes.
    pub fn with_scopes(mut self, scopes: Vec<String>) -> Self {
        self.scopes = scopes;
        self
    }

    /// Get the access token value (use sparingly).
    pub fn access_token(&self) -> &str {
        self.access_token.expose_secret()
    }

    /// Get the token type.
    pub fn token_type(&self) -> &str {
        &self.token_type
    }

    /// Get the provider.
    pub fn provider(&self) -> &str {
        &self.provider
    }

    /// Get the scopes.
    pub fn scopes(&self) -> &[String] {
        &self.scopes
    }

    /// Check if the token is expired.
    pub fn is_expired(&self) -> bool {
        if let Some(expires_at) = self.expires_at {
            current_timestamp() >= expires_at
        } else {
            false
        }
    }

    /// Check if the token will expire soon.
    pub fn expires_soon(&self, threshold_secs: u64) -> bool {
        if let Some(expires_at) = self.expires_at {
            current_timestamp() + threshold_secs >= expires_at
        } else {
            false
        }
    }

    /// Check if the token can be refreshed.
    pub fn can_refresh(&self) -> bool {
        self.refresh_token.is_some()
    }

    /// Get the refresh token if available.
    pub fn refresh_token(&self) -> Option<&str> {
        self.refresh_token.as_ref().map(|t| t.expose_secret())
    }

    /// Get the authorization header value.
    pub fn authorization_header(&self) -> String {
        format!("{} {}", self.token_type, self.access_token.expose_secret())
    }

    /// Get time until expiration.
    pub fn time_until_expiry(&self) -> Option<Duration> {
        self.expires_at.map(|expires_at| {
            let now = current_timestamp();
            if now >= expires_at {
                Duration::ZERO
            } else {
                Duration::from_secs(expires_at - now)
            }
        })
    }
}

/// Configuration for the AuthManager.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthManagerConfig {
    /// Path to Cortex home directory.
    pub cortex_home: PathBuf,
    /// Credentials storage mode.
    pub credentials_store_mode: CredentialsStoreMode,
    /// Token refresh threshold in seconds.
    pub refresh_threshold_secs: u64,
    /// Default token TTL in seconds.
    pub default_token_ttl_secs: u64,
    /// Enable automatic token refresh.
    pub auto_refresh: bool,
    /// Enable environment variable API key loading.
    pub enable_env_api_key: bool,
}

impl Default for AuthManagerConfig {
    fn default() -> Self {
        let cortex_home = dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(".cortex");

        Self {
            cortex_home,
            credentials_store_mode: CredentialsStoreMode::Auto,
            refresh_threshold_secs: DEFAULT_REFRESH_THRESHOLD_SECS,
            default_token_ttl_secs: DEFAULT_TOKEN_TTL_SECS,
            auto_refresh: true,
            enable_env_api_key: true,
        }
    }
}

impl AuthManagerConfig {
    /// Create a new configuration with the specified Cortex home.
    pub fn with_cortex_home(cortex_home: impl Into<PathBuf>) -> Self {
        Self {
            cortex_home: cortex_home.into(),
            ..Default::default()
        }
    }
}

/// Cached authentication state.
#[derive(Debug)]
struct CachedAuth {
    /// The cached token.
    token: Option<AuthToken>,
    /// Time of last refresh.
    last_refresh: Option<Instant>,
}

impl Default for CachedAuth {
    fn default() -> Self {
        Self {
            token: None,
            last_refresh: None,
        }
    }
}

/// Centralized authentication manager providing a single source of truth
/// for authentication state across the Cortex CLI application.
///
/// The AuthManager handles:
/// - Loading credentials from keyring or environment
/// - Caching tokens with automatic refresh
/// - Thread-safe access to authentication state
pub struct AuthManager {
    /// Cached authentication state.
    cache: RwLock<CachedAuth>,
    /// Keyring store for credential storage.
    keyring: Arc<dyn KeyringStore>,
    /// Configuration.
    config: AuthManagerConfig,
}

impl std::fmt::Debug for AuthManager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AuthManager")
            .field("config", &self.config)
            .finish()
    }
}

impl AuthManager {
    /// Create a new AuthManager with the specified configuration and keyring store.
    pub fn new(keyring: Arc<dyn KeyringStore>, config: AuthManagerConfig) -> Self {
        Self {
            cache: RwLock::new(CachedAuth::default()),
            keyring,
            config,
        }
    }

    /// Create a new AuthManager with default keyring store.
    pub fn with_config(config: AuthManagerConfig) -> Self {
        Self::new(Arc::new(DefaultKeyringStore), config)
    }

    /// Create a new AuthManager with default configuration.
    pub fn with_defaults() -> Self {
        Self::with_config(AuthManagerConfig::default())
    }

    /// Get a valid auth token, refreshing if needed.
    ///
    /// This is the primary method for obtaining authentication credentials.
    /// It will:
    /// 1. Return the cached token if valid
    /// 2. Refresh the token if it's about to expire
    /// 3. Load from keyring if no cached token
    /// 4. Check environment variables as fallback
    pub async fn auth(&self) -> AuthResult<AuthToken> {
        trace!("AuthManager.auth: checking authentication state");

        // First check cache
        {
            let cache = self.cache.read().await;
            if let Some(ref token) = cache.token {
                if !token.is_expired() && !token.expires_soon(self.config.refresh_threshold_secs) {
                    trace!("AuthManager.auth: returning cached token");
                    return Ok(token.clone());
                }
            }
        }

        // Try to refresh or load
        self.refresh_or_load().await
    }

    /// Get cached auth without attempting refresh.
    ///
    /// Returns `None` if no token is cached or if the cached token is expired.
    pub fn auth_cached(&self) -> Option<AuthToken> {
        // Use blocking read for sync access
        let cache = self.cache.blocking_read();
        cache.token.as_ref().filter(|t| !t.is_expired()).cloned()
    }

    /// Force reload authentication from storage.
    ///
    /// Clears the cache and reloads credentials from keyring or environment.
    pub async fn reload(&self) -> AuthResult<()> {
        info!("AuthManager.reload: reloading authentication from storage");

        let token = self.load_from_storage().await?;

        let mut cache = self.cache.write().await;
        cache.token = token;
        cache.last_refresh = Some(Instant::now());

        Ok(())
    }

    /// Clear authentication and logout.
    ///
    /// Removes credentials from both cache and keyring storage.
    pub async fn logout(&self) -> AuthResult<()> {
        info!("AuthManager.logout: clearing authentication");

        // Clear cache
        {
            let mut cache = self.cache.write().await;
            cache.token = None;
            cache.last_refresh = None;
        }

        // Clear keyring entries
        let accounts = ["access_token", "refresh_token", "api_key"];
        for account in accounts {
            if let Err(e) = self.keyring.delete(KEYRING_SERVICE, account) {
                warn!(
                    "AuthManager.logout: failed to delete {} from keyring: {}",
                    account, e
                );
            }
        }

        // Clear auth file if exists
        let auth_file = self.config.cortex_home.join("auth.json");
        if auth_file.exists() {
            if let Err(e) = tokio::fs::remove_file(&auth_file).await {
                warn!(
                    "AuthManager.logout: failed to remove auth file: {}",
                    e
                );
            }
        }

        Ok(())
    }

    /// Check if currently authenticated.
    pub fn is_authenticated(&self) -> bool {
        self.auth_cached().is_some()
    }

    /// Get the current authentication provider.
    pub fn current_provider(&self) -> Option<String> {
        self.auth_cached().map(|t| t.provider)
    }

    /// Save an API key to keyring.
    pub async fn save_api_key(&self, provider: &str, api_key: &str) -> AuthResult<()> {
        debug!("AuthManager.save_api_key: saving API key for {}", provider);

        let account = format!("api_key_{}", provider);
        self.keyring
            .save(KEYRING_SERVICE, &account, api_key)
            .map_err(|e| AuthError::KeyringError(e.to_string()))?;

        // Update cache with new token
        let token = AuthToken::new(api_key, "Bearer", provider);
        let mut cache = self.cache.write().await;
        cache.token = Some(token);
        cache.last_refresh = Some(Instant::now());

        Ok(())
    }

    /// Save OAuth tokens to keyring.
    pub async fn save_oauth_tokens(
        &self,
        provider: &str,
        access_token: &str,
        refresh_token: Option<&str>,
        expires_at: Option<u64>,
    ) -> AuthResult<()> {
        debug!("AuthManager.save_oauth_tokens: saving tokens for {}", provider);

        // Save access token
        let access_account = format!("access_token_{}", provider);
        self.keyring
            .save(KEYRING_SERVICE, &access_account, access_token)
            .map_err(|e| AuthError::KeyringError(e.to_string()))?;

        // Save refresh token if provided
        if let Some(refresh) = refresh_token {
            let refresh_account = format!("refresh_token_{}", provider);
            self.keyring
                .save(KEYRING_SERVICE, &refresh_account, refresh)
                .map_err(|e| AuthError::KeyringError(e.to_string()))?;
        }

        // Update cache
        let mut token = AuthToken::new(access_token, "Bearer", provider);
        if let Some(exp) = expires_at {
            token = token.with_expiry(exp);
        }
        if let Some(refresh) = refresh_token {
            token = token.with_refresh_token(refresh);
        }

        let mut cache = self.cache.write().await;
        cache.token = Some(token);
        cache.last_refresh = Some(Instant::now());

        Ok(())
    }

    /// Internal: Refresh token or load from storage.
    async fn refresh_or_load(&self) -> AuthResult<AuthToken> {
        // Check if we need to refresh an existing token
        let needs_refresh = {
            let cache = self.cache.read().await;
            if let Some(ref token) = cache.token {
                token.can_refresh()
                    && (token.expires_soon(self.config.refresh_threshold_secs) || token.is_expired())
            } else {
                false
            }
        };

        if needs_refresh && self.config.auto_refresh {
            debug!("AuthManager: token needs refresh, attempting refresh");
            if let Ok(token) = self.refresh_token().await {
                return Ok(token);
            }
            warn!("AuthManager: token refresh failed, falling back to reload");
        }

        // Load from storage
        self.reload().await?;

        let cache = self.cache.read().await;
        cache
            .token
            .clone()
            .ok_or(AuthError::NotAuthenticated)
    }

    /// Internal: Attempt to refresh the token.
    async fn refresh_token(&self) -> AuthResult<AuthToken> {
        let refresh_token = {
            let cache = self.cache.read().await;
            cache
                .token
                .as_ref()
                .and_then(|t| t.refresh_token().map(|s| s.to_string()))
        };

        let refresh_token = refresh_token.ok_or_else(|| {
            AuthError::RefreshFailed("No refresh token available".to_string())
        })?;

        // Note: Actual token refresh would be implemented here
        // This would involve calling the OAuth provider's token endpoint
        // For now, return an error indicating refresh is not implemented
        Err(AuthError::RefreshFailed(
            "Token refresh not yet implemented - please re-authenticate".to_string(),
        ))
    }

    /// Internal: Load credentials from storage (keyring or environment).
    async fn load_from_storage(&self) -> AuthResult<Option<AuthToken>> {
        trace!("AuthManager.load_from_storage: loading credentials");

        // Check environment variables first if enabled
        if self.config.enable_env_api_key {
            if let Some(token) = self.load_from_env() {
                debug!("AuthManager: loaded credentials from environment");
                return Ok(Some(token));
            }
        }

        // Try to load from keyring
        if let Some(token) = self.load_from_keyring()? {
            debug!("AuthManager: loaded credentials from keyring");
            return Ok(Some(token));
        }

        // Try to load from auth file
        if let Some(token) = self.load_from_file().await? {
            debug!("AuthManager: loaded credentials from file");
            return Ok(Some(token));
        }

        debug!("AuthManager: no credentials found");
        Ok(None)
    }

    /// Internal: Load from environment variables.
    fn load_from_env(&self) -> Option<AuthToken> {
        // Check common API key environment variables
        let env_providers = [
            ("OPENAI_API_KEY", "openai"),
            ("ANTHROPIC_API_KEY", "anthropic"),
            ("CORTEX_API_KEY", "cortex"),
            ("GOOGLE_API_KEY", "google"),
            ("AZURE_OPENAI_API_KEY", "azure"),
        ];

        for (env_var, provider) in env_providers {
            if let Ok(key) = std::env::var(env_var) {
                let key = key.trim();
                if !key.is_empty() {
                    return Some(AuthToken::new(key, "Bearer", provider));
                }
            }
        }

        None
    }

    /// Internal: Load from keyring.
    fn load_from_keyring(&self) -> AuthResult<Option<AuthToken>> {
        // Try to load API keys for known providers
        let providers = ["openai", "anthropic", "cortex", "google", "azure"];

        for provider in providers {
            let account = format!("api_key_{}", provider);
            match self.keyring.load(KEYRING_SERVICE, &account) {
                Ok(Some(key)) => {
                    return Ok(Some(AuthToken::new(key, "Bearer", provider)));
                }
                Ok(None) => continue,
                Err(e) => {
                    trace!(
                        "AuthManager: keyring load error for {}: {}",
                        provider,
                        e
                    );
                    continue;
                }
            }
        }

        // Try to load OAuth access token
        let access_account = "access_token";
        if let Ok(Some(access_token)) = self.keyring.load(KEYRING_SERVICE, access_account) {
            let mut token = AuthToken::new(access_token, "Bearer", "oauth");

            // Try to load refresh token
            let refresh_account = "refresh_token";
            if let Ok(Some(refresh_token)) = self.keyring.load(KEYRING_SERVICE, refresh_account) {
                token = token.with_refresh_token(refresh_token);
            }

            return Ok(Some(token));
        }

        Ok(None)
    }

    /// Internal: Load from auth file.
    async fn load_from_file(&self) -> AuthResult<Option<AuthToken>> {
        let auth_file = self.config.cortex_home.join("auth.json");

        if !auth_file.exists() {
            return Ok(None);
        }

        let content = tokio::fs::read_to_string(&auth_file)
            .await
            .map_err(AuthError::IoError)?;

        // Parse the auth file
        let auth_data: serde_json::Value = serde_json::from_str(&content)
            .map_err(|e| AuthError::ParseError(e.to_string()))?;

        // Check for API key
        if let Some(api_key) = auth_data.get("OPENAI_API_KEY").and_then(|v| v.as_str()) {
            if !api_key.is_empty() {
                return Ok(Some(AuthToken::new(api_key, "Bearer", "openai")));
            }
        }

        // Check for tokens
        if let Some(tokens) = auth_data.get("tokens") {
            if let Some(access_token) = tokens.get("access_token").and_then(|v| v.as_str()) {
                let mut token = AuthToken::new(access_token, "Bearer", "chatgpt");

                if let Some(refresh_token) = tokens.get("refresh_token").and_then(|v| v.as_str()) {
                    token = token.with_refresh_token(refresh_token);
                }

                return Ok(Some(token));
            }
        }

        Ok(None)
    }
}

// ============================================================================
// Singleton Pattern
// ============================================================================

/// Global singleton instance of the AuthManager.
static AUTH_MANAGER: OnceCell<AuthManager> = OnceCell::new();

/// Initialize the global AuthManager singleton.
///
/// This should be called once at application startup. Subsequent calls
/// will be ignored.
///
/// # Arguments
///
/// * `config` - Configuration for the AuthManager
///
/// # Example
///
/// ```ignore
/// use cortex_engine::auth_manager::{init_auth_manager, AuthManagerConfig};
///
/// let config = AuthManagerConfig::default();
/// init_auth_manager(config);
/// ```
pub fn init_auth_manager(config: AuthManagerConfig) {
    let _ = AUTH_MANAGER.set(AuthManager::with_config(config));
}

/// Initialize the global AuthManager with a custom keyring store.
///
/// This is useful for testing or when using a custom credential backend.
pub fn init_auth_manager_with_keyring(keyring: Arc<dyn KeyringStore>, config: AuthManagerConfig) {
    let _ = AUTH_MANAGER.set(AuthManager::new(keyring, config));
}

/// Get a reference to the global AuthManager.
///
/// # Panics
///
/// Panics if the AuthManager has not been initialized. Call `init_auth_manager()`
/// first, or use `try_get_auth_manager()` for a non-panicking version.
///
/// # Example
///
/// ```ignore
/// use cortex_engine::auth_manager::get_auth_manager;
///
/// let manager = get_auth_manager();
/// let token = manager.auth().await?;
/// ```
pub fn get_auth_manager() -> &'static AuthManager {
    AUTH_MANAGER
        .get()
        .expect("AuthManager not initialized. Call init_auth_manager() first.")
}

/// Try to get a reference to the global AuthManager.
///
/// Returns `None` if the AuthManager has not been initialized.
pub fn try_get_auth_manager() -> Option<&'static AuthManager> {
    AUTH_MANAGER.get()
}

/// Check if the global AuthManager has been initialized.
pub fn is_auth_manager_initialized() -> bool {
    AUTH_MANAGER.get().is_some()
}

// ============================================================================
// Utility Functions
// ============================================================================

/// Get the current Unix timestamp in seconds.
fn current_timestamp() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cortex_keyring_store::tests::MockKeyringStore;

    fn create_test_manager() -> AuthManager {
        let keyring = Arc::new(MockKeyringStore::default());
        let config = AuthManagerConfig::default();
        AuthManager::new(keyring, config)
    }

    #[test]
    fn test_auth_token_creation() {
        let token = AuthToken::new("test-token", "Bearer", "openai");
        assert_eq!(token.access_token(), "test-token");
        assert_eq!(token.token_type(), "Bearer");
        assert_eq!(token.provider(), "openai");
        assert!(!token.is_expired());
    }

    #[test]
    fn test_auth_token_with_expiry() {
        let future_time = current_timestamp() + 3600;
        let token = AuthToken::new("test-token", "Bearer", "openai")
            .with_expiry(future_time);
        
        assert!(!token.is_expired());
        assert!(!token.expires_soon(300));
    }

    #[test]
    fn test_auth_token_expired() {
        let past_time = current_timestamp() - 100;
        let token = AuthToken::new("test-token", "Bearer", "openai")
            .with_expiry(past_time);
        
        assert!(token.is_expired());
    }

    #[test]
    fn test_auth_token_with_refresh() {
        let token = AuthToken::new("test-token", "Bearer", "openai")
            .with_refresh_token("refresh-token");
        
        assert!(token.can_refresh());
        assert_eq!(token.refresh_token(), Some("refresh-token"));
    }

    #[test]
    fn test_auth_token_authorization_header() {
        let token = AuthToken::new("test-token", "Bearer", "openai");
        assert_eq!(token.authorization_header(), "Bearer test-token");
    }

    #[test]
    fn test_auth_manager_config_default() {
        let config = AuthManagerConfig::default();
        assert!(config.auto_refresh);
        assert!(config.enable_env_api_key);
        assert_eq!(config.refresh_threshold_secs, DEFAULT_REFRESH_THRESHOLD_SECS);
    }

    #[test]
    fn test_auth_manager_is_not_authenticated_initially() {
        let manager = create_test_manager();
        assert!(!manager.is_authenticated());
    }

    #[tokio::test]
    async fn test_auth_manager_save_and_load_api_key() {
        let keyring = Arc::new(MockKeyringStore::default());
        let config = AuthManagerConfig::default();
        let manager = AuthManager::new(keyring.clone(), config);

        // Save API key
        manager.save_api_key("openai", "sk-test-key").await.unwrap();

        // Should be authenticated now
        assert!(manager.is_authenticated());

        // Verify the token
        let token = manager.auth_cached().unwrap();
        assert_eq!(token.access_token(), "sk-test-key");
        assert_eq!(token.provider(), "openai");
    }

    #[tokio::test]
    async fn test_auth_manager_logout() {
        let keyring = Arc::new(MockKeyringStore::default());
        let config = AuthManagerConfig::default();
        let manager = AuthManager::new(keyring, config);

        // Save and verify
        manager.save_api_key("openai", "sk-test-key").await.unwrap();
        assert!(manager.is_authenticated());

        // Logout
        manager.logout().await.unwrap();
        assert!(!manager.is_authenticated());
    }

    #[tokio::test]
    async fn test_auth_manager_oauth_tokens() {
        let keyring = Arc::new(MockKeyringStore::default());
        let config = AuthManagerConfig::default();
        let manager = AuthManager::new(keyring, config);

        let expires_at = current_timestamp() + 3600;
        manager
            .save_oauth_tokens(
                "chatgpt",
                "access-token-123",
                Some("refresh-token-456"),
                Some(expires_at),
            )
            .await
            .unwrap();

        let token = manager.auth_cached().unwrap();
        assert_eq!(token.access_token(), "access-token-123");
        assert!(token.can_refresh());
        assert!(!token.is_expired());
    }
}
