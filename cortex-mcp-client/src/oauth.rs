//! OAuth credential storage for MCP OAuth authentication.
//!
//! This module provides persistent storage for OAuth tokens used in MCP client authentication.
//! It supports multiple storage backends:
//! - OS-native keyring (Windows Credential Manager, macOS Keychain, Linux Secret Service)
//! - File-based storage in ~/.cortex/.credentials.json as a fallback
//!
//! Security features:
//! - Keyring storage is preferred for better security
//! - File storage uses 0600 permissions on Unix systems
//! - URLs are hashed using SHA256 for storage keys

use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result};
use cortex_common::dirs::get_cortex_home;
use cortex_keyring_store::{CredentialStoreError, DefaultKeyringStore, KeyringStore};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tracing::warn;

/// Keyring service name for OAuth credentials.
const KEYRING_SERVICE: &str = "Cortex MCP OAuth";

/// Fallback credentials file name.
const FALLBACK_FILENAME: &str = ".credentials.json";

/// Stored OAuth tokens for persistent credential storage.
///
/// Contains all the information needed to restore an OAuth session:
/// - Server identification (name and URL)
/// - Client credentials
/// - Access and refresh tokens with expiration
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StoredOAuthTokens {
    /// Human-readable name of the MCP server.
    pub server_name: String,
    /// URL of the MCP server.
    pub url: String,
    /// OAuth client ID used for authentication.
    pub client_id: String,
    /// OAuth access token.
    pub access_token: String,
    /// OAuth refresh token (if available).
    pub refresh_token: Option<String>,
    /// Token expiration timestamp in milliseconds since Unix epoch.
    pub expires_at: Option<u64>,
}

/// Determine where Cortex should store and read MCP OAuth credentials.
///
/// This enum controls the storage backend for OAuth tokens:
/// - `Auto`: Use keyring when available, fall back to file storage
/// - `File`: Always use file storage (in ~/.cortex/.credentials.json)
/// - `Keyring`: Always use keyring, fail if unavailable
#[derive(Debug, Default, Copy, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum OAuthCredentialsStoreMode {
    /// Use keyring when available; otherwise, fall back to file storage.
    ///
    /// This is the recommended mode for most users. Credentials stored in
    /// the keyring are only readable by Cortex unless the user explicitly
    /// grants access via OS-level keyring permissions.
    #[default]
    Auto,

    /// Persist credentials in a file (e.g., ~/.cortex/.credentials.json).
    ///
    /// Use this mode when keyring access is unreliable or unavailable.
    /// The file will be readable to Cortex and other applications running
    /// as the same user.
    File,

    /// Persist credentials in the keyring only. Fail if unavailable.
    ///
    /// Use this mode when you require keyring-only storage and want
    /// explicit failure if the keyring is not accessible.
    Keyring,
}

/// OAuth token persistor for MCP server authentication.
///
/// Manages the storage and retrieval of OAuth tokens using the configured
/// storage backend (keyring or file-based).
///
/// # Example
///
/// ```ignore
/// use cortex_mcp_client::oauth::{OAuthPersistor, OAuthCredentialsStoreMode, StoredOAuthTokens};
///
/// let persistor = OAuthPersistor::new(
///     "my-server".to_string(),
///     "https://mcp.example.com".to_string(),
///     OAuthCredentialsStoreMode::Auto,
/// );
///
/// // Save tokens
/// let tokens = StoredOAuthTokens {
///     server_name: "my-server".to_string(),
///     url: "https://mcp.example.com".to_string(),
///     client_id: "client-123".to_string(),
///     access_token: "access-token".to_string(),
///     refresh_token: Some("refresh-token".to_string()),
///     expires_at: Some(1700000000000),
/// };
/// persistor.save(&tokens).await?;
///
/// // Load tokens
/// let loaded = persistor.load().await?;
/// ```
pub struct OAuthPersistor {
    /// Server name for identification.
    server_name: String,
    /// Server URL for key computation.
    url: String,
    /// Storage mode configuration.
    store_mode: OAuthCredentialsStoreMode,
    /// Optional keyring store (can be mocked for testing).
    keyring: Option<Arc<dyn KeyringStore>>,
}

impl OAuthPersistor {
    /// Create a new OAuth persistor with default keyring.
    ///
    /// # Arguments
    ///
    /// * `server_name` - Human-readable name for the MCP server
    /// * `url` - URL of the MCP server (used for key computation)
    /// * `store_mode` - Storage backend to use
    pub fn new(
        server_name: String,
        url: String,
        store_mode: OAuthCredentialsStoreMode,
    ) -> Self {
        Self {
            server_name,
            url,
            store_mode,
            keyring: None,
        }
    }

    /// Create a new OAuth persistor with a custom keyring store.
    ///
    /// This is primarily useful for testing with a mock keyring.
    pub fn with_keyring(
        server_name: String,
        url: String,
        store_mode: OAuthCredentialsStoreMode,
        keyring: Arc<dyn KeyringStore>,
    ) -> Self {
        Self {
            server_name,
            url,
            store_mode,
            keyring: Some(keyring),
        }
    }

    /// Compute a storage key from the server URL using SHA256.
    ///
    /// The key is a hex-encoded prefix of the SHA256 hash of the URL,
    /// prefixed with "oauth_" for easy identification.
    ///
    /// # Arguments
    ///
    /// * `url` - The MCP server URL to hash
    ///
    /// # Returns
    ///
    /// A string in the format "oauth_{hash_prefix}"
    pub fn compute_store_key(url: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(url.as_bytes());
        let digest = hasher.finalize();
        // Use first 16 hex characters (8 bytes) for a reasonable key length
        format!("oauth_{:x}", digest).chars().take(23).collect()
    }

    /// Compute the full storage key including server name.
    fn compute_full_key(&self) -> String {
        let url_hash = Self::compute_store_key(&self.url);
        format!("{}|{}", self.server_name, url_hash)
    }

    /// Get the keyring store to use.
    fn get_keyring(&self) -> Box<dyn KeyringStore> {
        if let Some(ref keyring) = self.keyring {
            // Clone the Arc and return a wrapper
            Box::new(KeyringWrapper(keyring.clone()))
        } else {
            Box::new(DefaultKeyringStore)
        }
    }

    /// Save OAuth tokens to persistent storage.
    ///
    /// Depending on the storage mode:
    /// - `Auto`: Try keyring first, fall back to file on failure
    /// - `File`: Save directly to file
    /// - `Keyring`: Save to keyring only, fail if unavailable
    ///
    /// # Arguments
    ///
    /// * `tokens` - The OAuth tokens to save
    pub async fn save(&self, tokens: &StoredOAuthTokens) -> Result<()> {
        match self.store_mode {
            OAuthCredentialsStoreMode::Auto => {
                self.save_with_keyring_fallback_to_file(tokens)
            }
            OAuthCredentialsStoreMode::File => {
                save_tokens_to_file(tokens)
            }
            OAuthCredentialsStoreMode::Keyring => {
                self.save_to_keyring(tokens)
                    .context("failed to save OAuth tokens to keyring")
            }
        }
    }

    /// Load OAuth tokens from persistent storage.
    ///
    /// Depending on the storage mode:
    /// - `Auto`: Try keyring first, fall back to file on failure/missing
    /// - `File`: Load from file only
    /// - `Keyring`: Load from keyring only
    ///
    /// # Returns
    ///
    /// `Ok(Some(tokens))` if tokens were found and loaded successfully,
    /// `Ok(None)` if no tokens exist for this server,
    /// `Err` on storage access failure.
    pub async fn load(&self) -> Result<Option<StoredOAuthTokens>> {
        match self.store_mode {
            OAuthCredentialsStoreMode::Auto => {
                self.load_with_keyring_fallback_to_file()
            }
            OAuthCredentialsStoreMode::File => {
                load_tokens_from_file(&self.server_name, &self.url)
            }
            OAuthCredentialsStoreMode::Keyring => {
                self.load_from_keyring()
                    .context("failed to load OAuth tokens from keyring")
            }
        }
    }

    /// Delete OAuth tokens from persistent storage.
    ///
    /// Attempts to remove tokens from both keyring and file storage
    /// (unless the mode is `File`-only).
    ///
    /// # Returns
    ///
    /// `Ok(true)` if tokens were deleted,
    /// `Ok(false)` if no tokens existed,
    /// `Err` on storage access failure.
    pub async fn delete(&self) -> Result<bool> {
        let key = self.compute_full_key();
        let keyring = self.get_keyring();
        
        let keyring_result = keyring.delete(KEYRING_SERVICE, &key);
        let keyring_removed = match keyring_result {
            Ok(removed) => removed,
            Err(error) => {
                let message = error.message();
                warn!("failed to delete OAuth tokens from keyring: {message}");
                match self.store_mode {
                    OAuthCredentialsStoreMode::Auto | OAuthCredentialsStoreMode::Keyring => {
                        return Err(error.into_error())
                            .context("failed to delete OAuth tokens from keyring");
                    }
                    OAuthCredentialsStoreMode::File => false,
                }
            }
        };

        let file_removed = delete_tokens_from_file(&key)?;
        Ok(keyring_removed || file_removed)
    }

    /// Save tokens to keyring.
    fn save_to_keyring(&self, tokens: &StoredOAuthTokens) -> Result<()> {
        let serialized = serde_json::to_string(tokens)
            .context("failed to serialize OAuth tokens")?;
        let key = self.compute_full_key();
        let keyring = self.get_keyring();

        keyring
            .save(KEYRING_SERVICE, &key, &serialized)
            .map_err(|e| anyhow::anyhow!("keyring save failed: {}", e.message()))
    }

    /// Save tokens with keyring fallback to file.
    fn save_with_keyring_fallback_to_file(&self, tokens: &StoredOAuthTokens) -> Result<()> {
        match self.save_to_keyring(tokens) {
            Ok(()) => {
                // Successfully saved to keyring, try to clean up any old file entry
                let key = self.compute_full_key();
                if let Err(error) = delete_tokens_from_file(&key) {
                    warn!("failed to remove OAuth tokens from fallback storage: {error:?}");
                }
                Ok(())
            }
            Err(error) => {
                let message = error.to_string();
                warn!("falling back to file storage for OAuth tokens: {message}");
                save_tokens_to_file(tokens)
                    .with_context(|| format!("failed to write OAuth tokens to keyring: {message}"))
            }
        }
    }

    /// Load tokens from keyring.
    fn load_from_keyring(&self) -> Result<Option<StoredOAuthTokens>> {
        let key = self.compute_full_key();
        let keyring = self.get_keyring();

        match keyring.load(KEYRING_SERVICE, &key) {
            Ok(Some(serialized)) => {
                let tokens: StoredOAuthTokens = serde_json::from_str(&serialized)
                    .context("failed to deserialize OAuth tokens from keyring")?;
                Ok(Some(tokens))
            }
            Ok(None) => Ok(None),
            Err(error) => Err(anyhow::anyhow!("keyring load failed: {}", error.message())),
        }
    }

    /// Load tokens with keyring fallback to file.
    fn load_with_keyring_fallback_to_file(&self) -> Result<Option<StoredOAuthTokens>> {
        match self.load_from_keyring() {
            Ok(Some(tokens)) => Ok(Some(tokens)),
            Ok(None) => load_tokens_from_file(&self.server_name, &self.url),
            Err(error) => {
                warn!("failed to read OAuth tokens from keyring: {error}");
                load_tokens_from_file(&self.server_name, &self.url)
                    .with_context(|| format!("failed to read OAuth tokens from keyring: {error}"))
            }
        }
    }
}

/// Wrapper to implement KeyringStore for Arc<dyn KeyringStore>.
struct KeyringWrapper(Arc<dyn KeyringStore>);

impl std::fmt::Debug for KeyringWrapper {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "KeyringWrapper(...)")
    }
}

impl KeyringStore for KeyringWrapper {
    fn load(
        &self,
        service: &str,
        account: &str,
    ) -> std::result::Result<Option<String>, CredentialStoreError> {
        self.0.load(service, account)
    }

    fn save(
        &self,
        service: &str,
        account: &str,
        value: &str,
    ) -> std::result::Result<(), CredentialStoreError> {
        self.0.save(service, account, value)
    }

    fn delete(
        &self,
        service: &str,
        account: &str,
    ) -> std::result::Result<bool, CredentialStoreError> {
        self.0.delete(service, account)
    }
}

// ============================================================================
// File-based fallback storage
// ============================================================================

/// Fallback file entry structure.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct FallbackTokenEntry {
    server_name: String,
    server_url: String,
    client_id: String,
    access_token: String,
    #[serde(default)]
    expires_at: Option<u64>,
    #[serde(default)]
    refresh_token: Option<String>,
}

/// Type alias for the fallback credentials file structure.
type FallbackFile = BTreeMap<String, FallbackTokenEntry>;

/// Get the path to the fallback credentials file.
fn fallback_file_path() -> Result<PathBuf> {
    let home = get_cortex_home()
        .context("failed to determine Cortex home directory")?;
    Ok(home.join(FALLBACK_FILENAME))
}

/// Read the fallback credentials file.
fn read_fallback_file() -> Result<Option<FallbackFile>> {
    let path = fallback_file_path()?;
    let contents = match fs::read_to_string(&path) {
        Ok(contents) => contents,
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(None),
        Err(err) => {
            return Err(err).context(format!(
                "failed to read credentials file at {}",
                path.display()
            ));
        }
    };

    match serde_json::from_str::<FallbackFile>(&contents) {
        Ok(store) => Ok(Some(store)),
        Err(e) => Err(e).context(format!(
            "failed to parse credentials file at {}",
            path.display()
        )),
    }
}

/// Write the fallback credentials file with proper permissions.
fn write_fallback_file(store: &FallbackFile) -> Result<()> {
    let path = fallback_file_path()?;

    if store.is_empty() {
        if path.exists() {
            fs::remove_file(&path)?;
        }
        return Ok(());
    }

    // Ensure parent directory exists
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    let serialized = serde_json::to_string_pretty(store)?;
    fs::write(&path, serialized)?;

    // Set file permissions to 0600 on Unix systems
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = fs::Permissions::from_mode(0o600);
        fs::set_permissions(&path, perms)?;
    }

    Ok(())
}

/// Save tokens to file storage.
fn save_tokens_to_file(tokens: &StoredOAuthTokens) -> Result<()> {
    let key = format!(
        "{}|{}",
        tokens.server_name,
        OAuthPersistor::compute_store_key(&tokens.url)
    );
    let mut store = read_fallback_file()?.unwrap_or_default();

    let entry = FallbackTokenEntry {
        server_name: tokens.server_name.clone(),
        server_url: tokens.url.clone(),
        client_id: tokens.client_id.clone(),
        access_token: tokens.access_token.clone(),
        expires_at: tokens.expires_at,
        refresh_token: tokens.refresh_token.clone(),
    };

    store.insert(key, entry);
    write_fallback_file(&store)
}

/// Load tokens from file storage.
fn load_tokens_from_file(server_name: &str, url: &str) -> Result<Option<StoredOAuthTokens>> {
    let Some(store) = read_fallback_file()? else {
        return Ok(None);
    };

    let key = format!(
        "{}|{}",
        server_name,
        OAuthPersistor::compute_store_key(url)
    );

    // First try exact key match
    if let Some(entry) = store.get(&key) {
        return Ok(Some(StoredOAuthTokens {
            server_name: entry.server_name.clone(),
            url: entry.server_url.clone(),
            client_id: entry.client_id.clone(),
            access_token: entry.access_token.clone(),
            refresh_token: entry.refresh_token.clone(),
            expires_at: entry.expires_at,
        }));
    }

    // Fallback: search by URL hash
    let url_hash = OAuthPersistor::compute_store_key(url);
    for entry in store.values() {
        let entry_hash = OAuthPersistor::compute_store_key(&entry.server_url);
        if entry_hash == url_hash {
            return Ok(Some(StoredOAuthTokens {
                server_name: entry.server_name.clone(),
                url: entry.server_url.clone(),
                client_id: entry.client_id.clone(),
                access_token: entry.access_token.clone(),
                refresh_token: entry.refresh_token.clone(),
                expires_at: entry.expires_at,
            }));
        }
    }

    Ok(None)
}

/// Delete tokens from file storage.
fn delete_tokens_from_file(key: &str) -> Result<bool> {
    let mut store = match read_fallback_file()? {
        Some(store) => store,
        None => return Ok(false),
    };

    let removed = store.remove(key).is_some();

    if removed {
        write_fallback_file(&store)?;
    }

    Ok(removed)
}

// ============================================================================
// OAuth 2.0 Flow Types
// ============================================================================

use base64::Engine;
use oauth2::{
    AuthorizationCode, CsrfToken, PkceCodeChallenge, PkceCodeVerifier,
    RedirectUrl, TokenResponse as OAuth2TokenResponse, basic::BasicClient,
};
use rand::Rng;
use url::Url;

/// OAuth configuration for an MCP server.
#[derive(Debug, Clone)]
pub struct OAuthConfig {
    /// Client ID for OAuth authentication.
    pub client_id: String,
    /// Client secret (optional, for confidential clients).
    pub client_secret: Option<String>,
    /// Authorization endpoint URL.
    pub auth_url: String,
    /// Token endpoint URL.
    pub token_url: String,
    /// Redirect URI for the OAuth callback.
    pub redirect_uri: String,
    /// OAuth scopes to request.
    pub scopes: Vec<String>,
}

/// OAuth tokens returned after successful authentication.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OAuthTokens {
    /// Access token for API requests.
    pub access_token: String,
    /// Refresh token for obtaining new access tokens.
    pub refresh_token: Option<String>,
    /// Token expiration time in seconds from issuance.
    pub expires_in: Option<u64>,
    /// OAuth scope granted.
    pub scope: Option<String>,
}

/// State for an ongoing OAuth flow.
pub struct OAuthFlowState {
    /// The authorization URL to open in the browser.
    pub auth_url: String,
    /// CSRF token for state validation.
    pub csrf_token: CsrfToken,
    /// PKCE code verifier for the token exchange.
    pub code_verifier: PkceCodeVerifier,
}

/// Start an OAuth authorization flow with PKCE.
///
/// # Arguments
///
/// * `config` - OAuth configuration
///
/// # Returns
///
/// An `OAuthFlowState` containing the authorization URL and PKCE verifier.
pub fn start_oauth_flow(config: &OAuthConfig) -> Result<OAuthFlowState> {
    use oauth2::{AuthUrl, ClientId, ClientSecret, TokenUrl};

    let auth_url = AuthUrl::new(config.auth_url.clone())
        .context("Invalid authorization URL")?;
    let token_url = TokenUrl::new(config.token_url.clone())
        .context("Invalid token URL")?;

    let mut client = BasicClient::new(ClientId::new(config.client_id.clone()))
        .set_auth_uri(auth_url)
        .set_token_uri(token_url);

    if let Some(secret) = &config.client_secret {
        client = client.set_client_secret(ClientSecret::new(secret.clone()));
    }

    let redirect_url = RedirectUrl::new(config.redirect_uri.clone())
        .context("Invalid redirect URI")?;
    client = client.set_redirect_uri(redirect_url);

    // Generate PKCE challenge
    let (pkce_challenge, pkce_verifier) = PkceCodeChallenge::new_random_sha256();

    // Generate authorization URL
    let mut auth_request = client
        .authorize_url(CsrfToken::new_random)
        .set_pkce_challenge(pkce_challenge);

    for scope in &config.scopes {
        auth_request = auth_request.add_scope(oauth2::Scope::new(scope.clone()));
    }

    let (auth_url, csrf_token) = auth_request.url();

    Ok(OAuthFlowState {
        auth_url: auth_url.to_string(),
        csrf_token,
        code_verifier: pkce_verifier,
    })
}

/// Exchange an authorization code for tokens.
///
/// # Arguments
///
/// * `config` - OAuth configuration
/// * `code` - Authorization code from the callback
/// * `code_verifier` - PKCE code verifier from the flow state
///
/// # Returns
///
/// The OAuth tokens on success.
pub async fn exchange_code_for_tokens(
    config: &OAuthConfig,
    code: &str,
    code_verifier: PkceCodeVerifier,
) -> Result<OAuthTokens> {
    use oauth2::{AuthUrl, ClientId, ClientSecret, TokenUrl};

    let auth_url = AuthUrl::new(config.auth_url.clone())
        .context("Invalid authorization URL")?;
    let token_url = TokenUrl::new(config.token_url.clone())
        .context("Invalid token URL")?;

    let mut client = BasicClient::new(ClientId::new(config.client_id.clone()))
        .set_auth_uri(auth_url)
        .set_token_uri(token_url);

    if let Some(secret) = &config.client_secret {
        client = client.set_client_secret(ClientSecret::new(secret.clone()));
    }

    let redirect_url = RedirectUrl::new(config.redirect_uri.clone())
        .context("Invalid redirect URI")?;
    client = client.set_redirect_uri(redirect_url);

    let http_client = reqwest::Client::new();
    let token_result = client
        .exchange_code(AuthorizationCode::new(code.to_string()))
        .set_pkce_verifier(code_verifier)
        .request_async(&http_client)
        .await
        .context("Token exchange failed")?;

    Ok(OAuthTokens {
        access_token: token_result.access_token().secret().to_string(),
        refresh_token: token_result.refresh_token().map(|t| t.secret().to_string()),
        expires_in: token_result.expires_in().map(|d| d.as_secs()),
        scope: token_result
            .scopes()
            .map(|s| s.iter().map(|sc| sc.to_string()).collect::<Vec<_>>().join(" ")),
    })
}

/// Refresh an access token using a refresh token.
///
/// # Arguments
///
/// * `config` - OAuth configuration
/// * `refresh_token` - The refresh token to use
///
/// # Returns
///
/// New OAuth tokens on success.
pub async fn refresh_access_token(
    config: &OAuthConfig,
    refresh_token: &str,
) -> Result<OAuthTokens> {
    use oauth2::{AuthUrl, ClientId, ClientSecret, RefreshToken, TokenUrl};

    let auth_url = AuthUrl::new(config.auth_url.clone())
        .context("Invalid authorization URL")?;
    let token_url = TokenUrl::new(config.token_url.clone())
        .context("Invalid token URL")?;

    let mut client = BasicClient::new(ClientId::new(config.client_id.clone()))
        .set_auth_uri(auth_url)
        .set_token_uri(token_url);

    if let Some(secret) = &config.client_secret {
        client = client.set_client_secret(ClientSecret::new(secret.clone()));
    }

    let http_client = reqwest::Client::new();
    let token_result = client
        .exchange_refresh_token(&RefreshToken::new(refresh_token.to_string()))
        .request_async(&http_client)
        .await
        .context("Token refresh failed")?;

    Ok(OAuthTokens {
        access_token: token_result.access_token().secret().to_string(),
        refresh_token: token_result.refresh_token().map(|t| t.secret().to_string()),
        expires_in: token_result.expires_in().map(|d| d.as_secs()),
        scope: token_result
            .scopes()
            .map(|s| s.iter().map(|sc| sc.to_string()).collect::<Vec<_>>().join(" ")),
    })
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use cortex_keyring_store::tests::MockKeyringStore;
    use std::sync::Mutex;
    use std::sync::MutexGuard;
    use std::sync::OnceLock;
    use std::sync::PoisonError;
    use tempfile::tempdir;

    /// Helper to set up a temporary CORTEX_HOME for tests.
    struct TempCortexHome {
        _guard: MutexGuard<'static, ()>,
        _dir: tempfile::TempDir,
    }

    impl TempCortexHome {
        fn new() -> Self {
            static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
            let guard = LOCK
                .get_or_init(Mutex::default)
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            let dir = tempdir().expect("create CORTEX_HOME temp dir");
            unsafe {
                std::env::set_var("CORTEX_HOME", dir.path());
            }
            Self {
                _guard: guard,
                _dir: dir,
            }
        }
    }

    impl Drop for TempCortexHome {
        fn drop(&mut self) {
            unsafe {
                std::env::remove_var("CORTEX_HOME");
            }
        }
    }

    fn sample_tokens() -> StoredOAuthTokens {
        StoredOAuthTokens {
            server_name: "test-server".to_string(),
            url: "https://mcp.example.com".to_string(),
            client_id: "client-123".to_string(),
            access_token: "access-token-abc".to_string(),
            refresh_token: Some("refresh-token-xyz".to_string()),
            expires_at: Some(1700000000000),
        }
    }

    #[test]
    fn test_compute_store_key() {
        let key = OAuthPersistor::compute_store_key("https://mcp.example.com");
        assert!(key.starts_with("oauth_"));
        assert_eq!(key.len(), 23); // "oauth_" (6) + 17 hex chars

        // Same URL should produce same key
        let key2 = OAuthPersistor::compute_store_key("https://mcp.example.com");
        assert_eq!(key, key2);

        // Different URL should produce different key
        let key3 = OAuthPersistor::compute_store_key("https://other.example.com");
        assert_ne!(key, key3);
    }

    #[test]
    fn test_stored_oauth_tokens_serialization() {
        let tokens = sample_tokens();
        let serialized = serde_json::to_string(&tokens).unwrap();
        let deserialized: StoredOAuthTokens = serde_json::from_str(&serialized).unwrap();
        assert_eq!(tokens, deserialized);
    }

    #[test]
    fn test_store_mode_default() {
        assert_eq!(
            OAuthCredentialsStoreMode::default(),
            OAuthCredentialsStoreMode::Auto
        );
    }

    #[tokio::test]
    async fn test_file_storage_save_and_load() {
        let _env = TempCortexHome::new();
        let tokens = sample_tokens();

        let persistor = OAuthPersistor::new(
            tokens.server_name.clone(),
            tokens.url.clone(),
            OAuthCredentialsStoreMode::File,
        );

        // Save
        persistor.save(&tokens).await.unwrap();

        // Load
        let loaded = persistor.load().await.unwrap().unwrap();
        assert_eq!(loaded.server_name, tokens.server_name);
        assert_eq!(loaded.url, tokens.url);
        assert_eq!(loaded.client_id, tokens.client_id);
        assert_eq!(loaded.access_token, tokens.access_token);
        assert_eq!(loaded.refresh_token, tokens.refresh_token);
        assert_eq!(loaded.expires_at, tokens.expires_at);
    }

    #[tokio::test]
    async fn test_file_storage_delete() {
        let _env = TempCortexHome::new();
        let tokens = sample_tokens();

        let persistor = OAuthPersistor::new(
            tokens.server_name.clone(),
            tokens.url.clone(),
            OAuthCredentialsStoreMode::File,
        );

        // Save
        persistor.save(&tokens).await.unwrap();

        // Delete
        let deleted = persistor.delete().await.unwrap();
        assert!(deleted);

        // Verify deleted
        let loaded = persistor.load().await.unwrap();
        assert!(loaded.is_none());
    }

    #[tokio::test]
    async fn test_keyring_storage_with_mock() {
        let _env = TempCortexHome::new();
        let mock_keyring = Arc::new(MockKeyringStore::default());
        let tokens = sample_tokens();

        let persistor = OAuthPersistor::with_keyring(
            tokens.server_name.clone(),
            tokens.url.clone(),
            OAuthCredentialsStoreMode::Keyring,
            mock_keyring.clone(),
        );

        // Save
        persistor.save(&tokens).await.unwrap();

        // Load
        let loaded = persistor.load().await.unwrap().unwrap();
        assert_eq!(loaded.server_name, tokens.server_name);
        assert_eq!(loaded.access_token, tokens.access_token);
    }

    #[tokio::test]
    async fn test_auto_mode_falls_back_to_file() {
        let _env = TempCortexHome::new();
        let mock_keyring = Arc::new(MockKeyringStore::default());
        let tokens = sample_tokens();

        // Set keyring to fail
        let key = format!(
            "{}|{}",
            tokens.server_name,
            OAuthPersistor::compute_store_key(&tokens.url)
        );
        mock_keyring.set_error(&key, keyring::Error::Invalid("error".into(), "save".into()));

        let persistor = OAuthPersistor::with_keyring(
            tokens.server_name.clone(),
            tokens.url.clone(),
            OAuthCredentialsStoreMode::Auto,
            mock_keyring,
        );

        // Save (should fall back to file)
        persistor.save(&tokens).await.unwrap();

        // Verify file exists
        let path = fallback_file_path().unwrap();
        assert!(path.exists());
    }

    #[test]
    fn test_file_permissions() {
        let _env = TempCortexHome::new();
        let tokens = sample_tokens();

        save_tokens_to_file(&tokens).unwrap();

        let path = fallback_file_path().unwrap();
        assert!(path.exists());

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let perms = fs::metadata(&path).unwrap().permissions();
            assert_eq!(perms.mode() & 0o777, 0o600);
        }
    }
}
