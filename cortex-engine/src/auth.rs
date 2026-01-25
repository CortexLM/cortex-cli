//! Authentication and authorization module.
//!
//! Provides secure authentication, token management, and access control
//! for the Cortex CLI and API services.
//!
//! Security features:
//! - OS keychain storage for API keys
//! - Encrypted tokens at rest
//! - Secure memory handling with secrecy crate
//! - Automatic memory zeroization

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::sync::RwLock;

use crate::error::{CortexError, Result};
use crate::secrets::{KeyringSecretStore, SecretStore, SecretType, SecretValue};

/// Keyring service name for credentials.
const KEYRING_SERVICE: &str = "Cortex-cli";

/// Keyring account prefix for API keys.
const KEYRING_APIKEY_PREFIX: &str = "apikey-";

/// Keyring account for OAuth tokens.
const KEYRING_OAUTH_ACCOUNT: &str = "oauth-tokens";

/// Authentication configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthConfig {
    /// Path to credentials file (fallback).
    pub credentials_path: PathBuf,
    /// Token refresh threshold (seconds before expiry).
    pub refresh_threshold: u64,
    /// Maximum cached tokens.
    pub max_cached_tokens: usize,
    /// Enable token caching.
    pub cache_enabled: bool,
    /// Default token TTL in seconds.
    pub default_ttl: u64,
    /// Enable automatic token refresh.
    pub auto_refresh: bool,
    /// Use keyring for credential storage.
    pub use_keyring: bool,
}

impl Default for AuthConfig {
    fn default() -> Self {
        let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
        Self {
            credentials_path: home.join(".config/Cortex/credentials.enc"),
            refresh_threshold: 300,
            max_cached_tokens: 100,
            cache_enabled: true,
            default_ttl: 3600,
            auto_refresh: true,
            use_keyring: true,
        }
    }
}

/// API key credential with secure storage.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiKeyCredential {
    /// Provider name (openai, anthropic, etc).
    pub provider: String,
    /// Key hash for validation (never store plaintext in serialized form).
    pub key_hash: String,
    /// Key prefix for display.
    pub key_prefix: String,
    /// Created timestamp.
    pub created_at: u64,
    /// Last used timestamp.
    pub last_used: Option<u64>,
    /// Custom name/label.
    pub label: Option<String>,
    /// Environment variable name if sourced from env.
    pub env_var: Option<String>,
}

/// Secure API key wrapper with automatic memory cleanup.
pub struct SecureApiKey {
    /// The API key (protected in memory).
    key: SecretString,
    /// Provider name.
    provider: String,
}

impl std::fmt::Debug for SecureApiKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SecureApiKey")
            .field("key", &"[REDACTED]")
            .field("provider", &self.provider)
            .finish()
    }
}

impl SecureApiKey {
    /// Create a new secure API key.
    pub fn new(provider: impl Into<String>, key: impl Into<String>) -> Self {
        Self {
            key: SecretString::from(key.into()),
            provider: provider.into(),
        }
    }

    /// Get the key value (use sparingly).
    pub fn expose(&self) -> &str {
        self.key.expose_secret()
    }

    /// Get the provider name.
    pub fn provider(&self) -> &str {
        &self.provider
    }

    /// Get a redacted version for display.
    pub fn redacted(&self) -> String {
        let exposed = self.key.expose_secret();
        if exposed.len() <= 8 {
            "****".to_string()
        } else {
            format!("{}...{}", &exposed[..8], &exposed[exposed.len() - 4..])
        }
    }

    /// Create credential metadata from this key.
    pub fn to_credential(&self) -> ApiKeyCredential {
        let exposed = self.key.expose_secret();
        ApiKeyCredential {
            provider: self.provider.clone(),
            key_hash: hash_key(exposed),
            key_prefix: if exposed.len() > 8 {
                format!("{}...", &exposed[..8])
            } else {
                exposed.to_string()
            },
            created_at: current_timestamp(),
            last_used: None,
            label: None,
            env_var: None,
        }
    }
}

impl ApiKeyCredential {
    /// Create a new API key credential (stores hash only).
    pub fn new(provider: &str, api_key: &str) -> Self {
        let key_hash = hash_key(api_key);
        let key_prefix = if api_key.len() > 8 {
            format!("{}...", &api_key[..8])
        } else {
            api_key.to_string()
        };

        Self {
            provider: provider.to_string(),
            key_hash,
            key_prefix,
            created_at: current_timestamp(),
            last_used: None,
            label: None,
            env_var: None,
        }
    }

    /// Create from environment variable.
    pub fn from_env(provider: &str, env_var: &str) -> Option<Self> {
        std::env::var(env_var).ok().map(|key| {
            let mut cred = Self::new(provider, &key);
            cred.env_var = Some(env_var.to_string());
            cred
        })
    }

    /// Validate the key matches the hash.
    pub fn validate(&self, key: &str) -> bool {
        hash_key(key) == self.key_hash
    }

    /// Update last used timestamp.
    pub fn touch(&mut self) {
        self.last_used = Some(current_timestamp());
    }

    /// Check if key is from environment.
    pub fn is_from_env(&self) -> bool {
        self.env_var.is_some()
    }

    /// Redact the key for display.
    pub fn redacted(&self) -> String {
        self.key_prefix.clone()
    }
}

/// OAuth2 token with secure storage.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OAuth2Token {
    /// Access token hash (for validation).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token_hash: Option<String>,
    /// Token type (usually "Bearer").
    pub token_type: String,
    /// Expiration timestamp.
    pub expires_at: u64,
    /// Whether refresh token exists (never serialize actual token).
    pub has_refresh_token: bool,
    /// Scopes granted.
    pub scopes: Vec<String>,
    /// Provider/issuer.
    pub provider: String,
}

/// Secure OAuth token wrapper.
pub struct SecureOAuth2Token {
    /// Access token (protected).
    access_token: SecretString,
    /// Refresh token if available (protected).
    refresh_token: Option<SecretString>,
    /// Token metadata.
    metadata: OAuth2Token,
}

impl std::fmt::Debug for SecureOAuth2Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SecureOAuth2Token")
            .field("access_token", &"[REDACTED]")
            .field(
                "refresh_token",
                &self.refresh_token.as_ref().map(|_| "[REDACTED]"),
            )
            .field("metadata", &self.metadata)
            .finish()
    }
}

impl SecureOAuth2Token {
    /// Create a new secure OAuth token.
    pub fn new(
        access_token: impl Into<String>,
        token_type: impl Into<String>,
        expires_at: u64,
        refresh_token: Option<String>,
        scopes: Vec<String>,
        provider: impl Into<String>,
    ) -> Self {
        let access = access_token.into();
        Self {
            access_token: SecretString::from(access.clone()),
            refresh_token: refresh_token.map(SecretString::from),
            metadata: OAuth2Token {
                token_hash: Some(hash_key(&access)),
                token_type: token_type.into(),
                expires_at,
                has_refresh_token: true,
                scopes,
                provider: provider.into(),
            },
        }
    }

    /// Get the access token (use sparingly).
    pub fn access_token(&self) -> &str {
        self.access_token.expose_secret()
    }

    /// Get the refresh token if available.
    pub fn refresh_token(&self) -> Option<&str> {
        self.refresh_token.as_ref().map(|t| t.expose_secret())
    }

    /// Check if token is expired.
    pub fn is_expired(&self) -> bool {
        current_timestamp() >= self.metadata.expires_at
    }

    /// Check if token will expire soon.
    pub fn expires_soon(&self, threshold_secs: u64) -> bool {
        current_timestamp() + threshold_secs >= self.metadata.expires_at
    }

    /// Get time until expiration.
    pub fn time_until_expiry(&self) -> Duration {
        let now = current_timestamp();
        if now >= self.metadata.expires_at {
            Duration::ZERO
        } else {
            Duration::from_secs(self.metadata.expires_at - now)
        }
    }

    /// Check if token can be refreshed.
    pub fn can_refresh(&self) -> bool {
        self.refresh_token.is_some()
    }

    /// Get authorization header value.
    pub fn authorization_header(&self) -> SecretString {
        SecretString::from(format!(
            "{} {}",
            self.metadata.token_type,
            self.access_token.expose_secret()
        ))
    }

    /// Get metadata (safe to serialize).
    pub fn metadata(&self) -> &OAuth2Token {
        &self.metadata
    }
}

impl OAuth2Token {
    /// Check if token is expired.
    pub fn is_expired(&self) -> bool {
        current_timestamp() >= self.expires_at
    }

    /// Check if token will expire soon.
    pub fn expires_soon(&self, threshold_secs: u64) -> bool {
        current_timestamp() + threshold_secs >= self.expires_at
    }

    /// Get time until expiration.
    pub fn time_until_expiry(&self) -> Duration {
        let now = current_timestamp();
        if now >= self.expires_at {
            Duration::ZERO
        } else {
            Duration::from_secs(self.expires_at - now)
        }
    }

    /// Check if token can be refreshed.
    pub fn can_refresh(&self) -> bool {
        self.has_refresh_token
    }
}

/// JWT claims.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JwtClaims {
    /// Subject (user ID).
    pub sub: String,
    /// Issuer.
    pub iss: String,
    /// Audience.
    pub aud: Vec<String>,
    /// Expiration time.
    pub exp: u64,
    /// Issued at.
    pub iat: u64,
    /// Not before.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nbf: Option<u64>,
    /// JWT ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jti: Option<String>,
    /// Custom claims.
    #[serde(flatten)]
    pub custom: HashMap<String, serde_json::Value>,
}

impl JwtClaims {
    /// Create new claims.
    pub fn new(sub: &str, iss: &str, ttl_secs: u64) -> Self {
        let now = current_timestamp();
        Self {
            sub: sub.to_string(),
            iss: iss.to_string(),
            aud: Vec::new(),
            exp: now + ttl_secs,
            iat: now,
            nbf: None,
            jti: None,
            custom: HashMap::new(),
        }
    }

    /// Check if expired.
    pub fn is_expired(&self) -> bool {
        current_timestamp() >= self.exp
    }

    /// Check if valid (not before).
    pub fn is_valid_time(&self) -> bool {
        let now = current_timestamp();
        if let Some(nbf) = self.nbf
            && now < nbf
        {
            return false;
        }
        now < self.exp
    }

    /// Add a custom claim.
    pub fn with_claim(mut self, key: &str, value: serde_json::Value) -> Self {
        self.custom.insert(key.to_string(), value);
        self
    }

    /// Add audience.
    pub fn with_audience(mut self, aud: &str) -> Self {
        self.aud.push(aud.to_string());
        self
    }
}

/// Secure credential store for managing authentication credentials.
#[derive(Debug)]
pub struct CredentialStore {
    /// Configuration.
    config: AuthConfig,
    /// Keyring store for primary storage.
    keyring_store: KeyringSecretStore,
    /// API key credentials metadata (not the actual keys).
    api_key_metadata: RwLock<HashMap<String, ApiKeyCredential>>,
    /// OAuth token metadata.
    oauth_metadata: RwLock<HashMap<String, OAuth2Token>>,
    /// Token cache.
    token_cache: RwLock<TokenCache>,
}

impl CredentialStore {
    /// Create a new credential store.
    pub fn new(config: AuthConfig) -> Self {
        Self {
            config,
            keyring_store: KeyringSecretStore::new(),
            api_key_metadata: RwLock::new(HashMap::new()),
            oauth_metadata: RwLock::new(HashMap::new()),
            token_cache: RwLock::new(TokenCache::new(100)),
        }
    }

    /// Load credentials metadata from file (not the actual secrets).
    pub async fn load(&self) -> Result<()> {
        let metadata_path = self.config.credentials_path.with_extension("meta.json");

        if !metadata_path.exists() {
            return Ok(());
        }

        let content = tokio::fs::read_to_string(&metadata_path)
            .await
            .map_err(CortexError::Io)?;

        let stored: StoredCredentialsMetadata = serde_json::from_str(&content)
            .map_err(|e| CortexError::config(format!("Invalid credentials metadata: {e}")))?;

        let mut api_keys = self.api_key_metadata.write().await;
        for cred in stored.api_keys {
            api_keys.insert(cred.provider.clone(), cred);
        }

        let mut oauth_tokens = self.oauth_metadata.write().await;
        for token in stored.oauth_tokens {
            if !token.is_expired() {
                oauth_tokens.insert(token.provider.clone(), token);
            }
        }

        Ok(())
    }

    /// Save credentials metadata to file.
    pub async fn save(&self) -> Result<()> {
        let metadata_path = self.config.credentials_path.with_extension("meta.json");

        // Ensure parent directory exists
        if let Some(parent) = metadata_path.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(CortexError::Io)?;
        }

        let api_keys = self.api_key_metadata.read().await;
        let oauth_tokens = self.oauth_metadata.read().await;

        let stored = StoredCredentialsMetadata {
            api_keys: api_keys.values().cloned().collect(),
            oauth_tokens: oauth_tokens.values().cloned().collect(),
        };

        let content = serde_json::to_string_pretty(&stored)
            .map_err(|e| CortexError::config(format!("Failed to serialize credentials: {e}")))?;

        tokio::fs::write(&metadata_path, content)
            .await
            .map_err(CortexError::Io)?;

        // Set restrictive permissions on Unix
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let perms = std::fs::Permissions::from_mode(0o600);
            std::fs::set_permissions(&metadata_path, perms).map_err(CortexError::Io)?;
        }

        Ok(())
    }

    /// Get API key for a provider (from keyring or environment).
    pub async fn get_api_key(&self, provider: &str) -> Option<SecureApiKey> {
        // First check environment
        let env_var = provider_env_var(provider);
        if let Ok(key) = std::env::var(&env_var) {
            return Some(SecureApiKey::new(provider, key));
        }

        // Then check keyring
        let keyring_key = format!("{}{}", KEYRING_APIKEY_PREFIX, provider);
        if let Ok(Some(secret)) = self.keyring_store.get(&keyring_key).await {
            return Some(SecureApiKey::new(provider, secret.value().to_string()));
        }

        None
    }

    /// Set API key for a provider (stores in keyring).
    pub async fn set_api_key(&self, provider: &str, api_key: &str) -> Result<()> {
        // Store in keyring
        let keyring_key = format!("{}{}", KEYRING_APIKEY_PREFIX, provider);
        let secret = SecretValue::simple(api_key, SecretType::ApiKey);
        self.keyring_store.set(&keyring_key, secret).await?;

        // Update metadata
        let cred = ApiKeyCredential::new(provider, api_key);
        let mut api_keys = self.api_key_metadata.write().await;
        api_keys.insert(provider.to_string(), cred);
        drop(api_keys);

        self.save().await
    }

    /// Remove API key for a provider.
    pub async fn remove_api_key(&self, provider: &str) -> Result<bool> {
        // Remove from keyring
        let keyring_key = format!("{}{}", KEYRING_APIKEY_PREFIX, provider);
        self.keyring_store.delete(&keyring_key).await?;

        // Remove metadata
        let mut api_keys = self.api_key_metadata.write().await;
        let removed = api_keys.remove(provider).is_some();
        drop(api_keys);

        if removed {
            self.save().await?;
        }

        Ok(removed)
    }

    /// List all providers with credentials.
    pub async fn list_providers(&self) -> Vec<ProviderCredentialInfo> {
        let api_keys = self.api_key_metadata.read().await;

        api_keys
            .values()
            .map(|cred| ProviderCredentialInfo {
                provider: cred.provider.clone(),
                key_prefix: cred.key_prefix.clone(),
                from_env: cred.is_from_env(),
                last_used: cred.last_used,
                label: cred.label.clone(),
            })
            .collect()
    }

    /// Get OAuth2 token for a provider.
    pub async fn get_oauth_token(&self, provider: &str) -> Option<SecureOAuth2Token> {
        // Get token from keyring
        let keyring_key = format!("oauth-{}", provider);
        if let Ok(Some(secret)) = self.keyring_store.get(&keyring_key).await {
            // Parse stored token data
            if let Ok(stored) = serde_json::from_str::<StoredOAuthToken>(secret.value()) {
                return Some(SecureOAuth2Token::new(
                    stored.access_token,
                    stored.token_type,
                    stored.expires_at,
                    stored.refresh_token,
                    stored.scopes,
                    provider,
                ));
            }
        }
        None
    }

    /// Set OAuth2 token for a provider.
    pub async fn set_oauth_token(&self, token: &SecureOAuth2Token) -> Result<()> {
        // Store in keyring
        let keyring_key = format!("oauth-{}", token.metadata.provider);
        let stored = StoredOAuthToken {
            access_token: token.access_token().to_string(),
            token_type: token.metadata.token_type.clone(),
            expires_at: token.metadata.expires_at,
            refresh_token: token.refresh_token().map(|s| s.to_string()),
            scopes: token.metadata.scopes.clone(),
        };
        let stored_json = serde_json::to_string(&stored)
            .map_err(|e| CortexError::Internal(format!("Failed to serialize token: {e}")))?;

        let secret = SecretValue::simple(stored_json, SecretType::AccessToken);
        self.keyring_store.set(&keyring_key, secret).await?;

        // Update metadata
        let mut tokens = self.oauth_metadata.write().await;
        tokens.insert(token.metadata.provider.clone(), token.metadata.clone());
        drop(tokens);

        self.save().await
    }

    /// Validate credentials for a provider.
    pub async fn validate(&self, provider: &str) -> CredentialValidation {
        if self.get_api_key(provider).await.is_some() {
            CredentialValidation {
                valid: true,
                provider: provider.to_string(),
                credential_type: CredentialType::ApiKey,
                message: None,
            }
        } else if let Some(token) = self.get_oauth_token(provider).await {
            if token.is_expired() {
                CredentialValidation {
                    valid: false,
                    provider: provider.to_string(),
                    credential_type: CredentialType::OAuth2,
                    message: Some("Token expired".to_string()),
                }
            } else {
                CredentialValidation {
                    valid: true,
                    provider: provider.to_string(),
                    credential_type: CredentialType::OAuth2,
                    message: None,
                }
            }
        } else {
            CredentialValidation {
                valid: false,
                provider: provider.to_string(),
                credential_type: CredentialType::None,
                message: Some("No credentials found".to_string()),
            }
        }
    }

    /// Clear all credentials.
    pub async fn clear(&self) -> Result<()> {
        // Clear keyring entries
        let api_keys = self.api_key_metadata.read().await;
        for provider in api_keys.keys() {
            let keyring_key = format!("{}{}", KEYRING_APIKEY_PREFIX, provider);
            let _ = self.keyring_store.delete(&keyring_key).await;
        }
        drop(api_keys);

        let oauth_tokens = self.oauth_metadata.read().await;
        for provider in oauth_tokens.keys() {
            let keyring_key = format!("oauth-{}", provider);
            let _ = self.keyring_store.delete(&keyring_key).await;
        }
        drop(oauth_tokens);

        // Clear metadata
        self.api_key_metadata.write().await.clear();
        self.oauth_metadata.write().await.clear();
        self.token_cache.write().await.clear();

        self.save().await
    }

    /// Load credentials from environment.
    pub async fn load_from_env(&self) {
        let providers = [
            "openai",
            "anthropic",
            "google",
            "azure",
            "cohere",
            "mistral",
        ];

        let mut api_keys = self.api_key_metadata.write().await;
        for provider in providers {
            let env_var = provider_env_var(provider);
            if let Some(cred) = ApiKeyCredential::from_env(provider, &env_var) {
                api_keys.insert(provider.to_string(), cred);
            }
        }
    }
}

/// Stored credentials metadata format (no actual secrets).
#[derive(Debug, Serialize, Deserialize)]
struct StoredCredentialsMetadata {
    api_keys: Vec<ApiKeyCredential>,
    oauth_tokens: Vec<OAuth2Token>,
}

/// Stored OAuth token (for keyring storage).
#[derive(Serialize, Deserialize)]
struct StoredOAuthToken {
    access_token: String,
    token_type: String,
    expires_at: u64,
    refresh_token: Option<String>,
    scopes: Vec<String>,
}

/// Provider credential info for listing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderCredentialInfo {
    /// Provider name.
    pub provider: String,
    /// Key prefix (redacted).
    pub key_prefix: String,
    /// Whether from environment.
    pub from_env: bool,
    /// Last used timestamp.
    pub last_used: Option<u64>,
    /// Custom label.
    pub label: Option<String>,
}

/// Credential validation result.
#[derive(Debug, Clone)]
pub struct CredentialValidation {
    /// Whether credentials are valid.
    pub valid: bool,
    /// Provider name.
    pub provider: String,
    /// Type of credential found.
    pub credential_type: CredentialType,
    /// Validation message.
    pub message: Option<String>,
}

/// Credential type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CredentialType {
    /// No credential.
    None,
    /// API key.
    ApiKey,
    /// OAuth2 token.
    OAuth2,
    /// JWT.
    Jwt,
}

/// Token cache.
#[derive(Debug)]
struct TokenCache {
    /// Cached tokens.
    tokens: HashMap<String, CachedToken>,
    /// Maximum cache size.
    max_size: usize,
}

impl TokenCache {
    fn new(max_size: usize) -> Self {
        Self {
            tokens: HashMap::new(),
            max_size,
        }
    }

    fn get(&self, key: &str) -> Option<&CachedToken> {
        self.tokens.get(key).filter(|t| !t.is_expired())
    }

    fn insert(&mut self, key: String, token: SecretString, ttl: Duration) {
        // Evict if at capacity
        if self.tokens.len() >= self.max_size {
            self.evict_expired();
            if self.tokens.len() >= self.max_size {
                // Remove oldest
                if let Some(oldest) = self
                    .tokens
                    .iter()
                    .min_by_key(|(_, t)| t.created_at)
                    .map(|(k, _)| k.clone())
                {
                    self.tokens.remove(&oldest);
                }
            }
        }

        self.tokens.insert(
            key,
            CachedToken {
                token,
                created_at: Instant::now(),
                ttl,
            },
        );
    }

    fn evict_expired(&mut self) {
        self.tokens.retain(|_, t| !t.is_expired());
    }

    fn clear(&mut self) {
        self.tokens.clear();
    }
}

/// Cached token entry with secure storage.
#[derive(Debug)]
struct CachedToken {
    token: SecretString,
    created_at: Instant,
    ttl: Duration,
}

impl CachedToken {
    fn is_expired(&self) -> bool {
        self.created_at.elapsed() >= self.ttl
    }
}

/// Authentication manager.
pub struct AuthManager {
    /// Credential store.
    store: Arc<CredentialStore>,
    /// Configuration.
    config: AuthConfig,
}

impl AuthManager {
    /// Create a new auth manager.
    pub fn new(config: AuthConfig) -> Self {
        let store = Arc::new(CredentialStore::new(config.clone()));
        Self { store, config }
    }

    /// Initialize the auth manager.
    pub async fn init(&self) -> Result<()> {
        self.store.load_from_env().await;
        self.store.load().await?;
        Ok(())
    }

    /// Get credentials for a provider.
    pub async fn get_credentials(&self, provider: &str) -> Result<AuthCredential> {
        if let Some(key) = self.store.get_api_key(provider).await {
            return Ok(AuthCredential::ApiKey(key));
        }

        if let Some(token) = self.store.get_oauth_token(provider).await {
            if !token.is_expired() {
                return Ok(AuthCredential::OAuth2(token));
            }

            // Try to refresh if possible
            if token.can_refresh() && self.config.auto_refresh {
                // Would refresh here in real implementation
            }
        }

        Err(CortexError::ApiKeyNotFound {
            provider: provider.to_string(),
        })
    }

    /// Set API key.
    pub async fn set_api_key(&self, provider: &str, key: &str) -> Result<()> {
        self.store.set_api_key(provider, key).await
    }

    /// Validate all credentials.
    pub async fn validate_all(&self) -> Vec<CredentialValidation> {
        let providers = self.store.list_providers().await;
        let mut results = Vec::new();

        for info in providers {
            results.push(self.store.validate(&info.provider).await);
        }

        results
    }

    /// Get credential store reference.
    pub fn store(&self) -> &Arc<CredentialStore> {
        &self.store
    }
}

/// Authentication credential types with secure storage.
#[derive(Debug)]
pub enum AuthCredential {
    /// API key.
    ApiKey(SecureApiKey),
    /// OAuth2 token.
    OAuth2(SecureOAuth2Token),
    /// JWT.
    Jwt(SecretString),
}

impl AuthCredential {
    /// Get authorization header value (returns SecretString).
    pub fn authorization_header(&self) -> SecretString {
        match self {
            Self::ApiKey(key) => SecretString::from(format!("Bearer {}", key.expose())),
            Self::OAuth2(token) => token.authorization_header(),
            Self::Jwt(token) => SecretString::from(format!("Bearer {}", token.expose_secret())),
        }
    }

    /// Check if credential is expired.
    pub fn is_expired(&self) -> bool {
        match self {
            Self::ApiKey(_) => false,
            Self::OAuth2(token) => token.is_expired(),
            Self::Jwt(_) => false, // Would need to decode to check
        }
    }
}

/// Get environment variable name for a provider.
fn provider_env_var(provider: &str) -> String {
    match provider.to_lowercase().as_str() {
        "openai" => "OPENAI_API_KEY".to_string(),
        "anthropic" => "ANTHROPIC_API_KEY".to_string(),
        "google" => "GOOGLE_API_KEY".to_string(),
        "azure" => "AZURE_OPENAI_API_KEY".to_string(),
        "cohere" => "COHERE_API_KEY".to_string(),
        "mistral" => "MISTRAL_API_KEY".to_string(),
        "groq" => "GROQ_API_KEY".to_string(),
        "together" => "TOGETHER_API_KEY".to_string(),
        "deepseek" => "DEEPSEEK_API_KEY".to_string(),
        "xai" => "XAI_API_KEY".to_string(),
        other => format!("{}_API_KEY", other.to_uppercase()),
    }
}

/// Hash an API key for storage.
fn hash_key(key: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(key.as_bytes());
    let result = hasher.finalize();
    BASE64.encode(result)
}

/// Get current Unix timestamp.
fn current_timestamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Generate a secure random token.
pub fn generate_token(length: usize) -> SecretString {
    use rand::Rng;
    let mut rng = rand::thread_rng();
    let bytes: Vec<u8> = (0..length).map(|_| rng.r#gen::<u8>()).collect();
    SecretString::from(BASE64.encode(bytes))
}

/// Validate an API key format.
pub fn validate_api_key_format(provider: &str, key: &str) -> bool {
    match provider {
        "openai" => key.starts_with("sk-") && key.len() > 20,
        "anthropic" => key.starts_with("sk-ant-") && key.len() > 20,
        "google" => key.len() > 20,
        _ => key.len() > 10,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_api_key_credential() {
        let cred = ApiKeyCredential::new("openai", "sk-test1234567890abcdef");
        assert_eq!(cred.provider, "openai");
        assert!(cred.key_prefix.starts_with("sk-test1"));
        assert!(cred.validate("sk-test1234567890abcdef"));
        assert!(!cred.validate("wrong-key"));
    }

    #[test]
    fn test_secure_api_key() {
        let key = SecureApiKey::new("openai", "sk-test1234567890abcdef");
        assert_eq!(key.provider(), "openai");
        assert_eq!(key.expose(), "sk-test1234567890abcdef");
        // redacted() returns first 8 chars + "..." + last 4 chars
        assert!(key.redacted().starts_with("sk-test1"));
        assert!(key.redacted().contains("..."));
    }

    #[test]
    fn test_oauth2_token_expiry() {
        let token = SecureOAuth2Token::new(
            "test-access-token",
            "Bearer",
            current_timestamp() + 3600,
            None,
            vec![],
            "test",
        );
        assert!(!token.is_expired());
        assert!(!token.expires_soon(300));
    }

    #[test]
    fn test_jwt_claims() {
        let claims = JwtClaims::new("user123", "Cortex", 3600);
        assert!(!claims.is_expired());
        assert!(claims.is_valid_time());
    }

    #[test]
    fn test_provider_env_var() {
        assert_eq!(provider_env_var("openai"), "OPENAI_API_KEY");
        assert_eq!(provider_env_var("anthropic"), "ANTHROPIC_API_KEY");
        assert_eq!(provider_env_var("custom"), "CUSTOM_API_KEY");
    }

    #[test]
    fn test_validate_api_key_format() {
        assert!(validate_api_key_format("openai", "sk-1234567890abcdefghij"));
        assert!(!validate_api_key_format("openai", "invalid"));
    }

    #[test]
    fn test_generate_token() {
        let token = generate_token(32);
        assert!(!token.expose_secret().is_empty());
    }
}
