#![allow(warnings, clippy::all)]
//! Cortex Login - Authentication module for Cortex CLI.
//!
//! Provides various authentication methods:
//! - API key authentication
//! - Device code OAuth flow
//! - PKCE OAuth flow
//!
//! Security features:
//! - OS keychain integration (Windows Credential Manager, macOS Keychain, Linux Secret Service)
//! - Encrypted file storage with AES-256-GCM
//! - Secure memory handling with secrecy crate
//! - File permissions enforcement (0600)

pub mod device_code_auth;
pub mod pkce;
mod server;

pub use device_code_auth::run_device_code_login;
pub use server::{LoginServer, ServerOptions, ShutdownHandle, run_login_server};

use anyhow::{Context, Result};
use secrecy::{ExposeSecret, SecretString};
use std::path::Path;
use std::time::Duration;
use zeroize::Zeroize;

/// Client ID for OAuth authentication.
pub const CLIENT_ID: &str = "cortex-cli";

/// Default OAuth issuer URL.
pub const DEFAULT_ISSUER: &str = "https://auth.cortex.foundation";

/// Environment variable for API key.
pub const API_KEY_ENV_VAR: &str = "CORTEX_API_KEY";

/// Service name for keyring storage.
pub const KEYRING_SERVICE: &str = "cortex-cli";

/// New service name for keyring storage
pub const KEYRING_SERVICE_NEW: &str = "cortex-cli";
/// Legacy service name (for migration)
pub const KEYRING_SERVICE_LEGACY: &str = "cortex-cli";

/// Account name for keyring storage.
pub const KEYRING_ACCOUNT: &str = "auth";

/// Authentication mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AuthMode {
    /// API key authentication.
    ApiKey,
    /// OAuth authentication.
    OAuth,
}

impl std::fmt::Display for AuthMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AuthMode::ApiKey => write!(f, "api_key"),
            AuthMode::OAuth => write!(f, "oauth"),
        }
    }
}

/// Authentication data stored locally (metadata only - secrets in keyring).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AuthData {
    /// Authentication mode.
    pub mode: AuthMode,
    /// Whether API key exists (actual key in keyring).
    #[serde(default)]
    pub has_api_key: bool,
    /// Whether access token exists (actual token in keyring).
    #[serde(default)]
    pub has_access_token: bool,
    /// Whether refresh token exists (actual token in keyring).
    #[serde(default)]
    pub has_refresh_token: bool,
    /// Token expiration timestamp.
    pub expires_at: Option<i64>,
    /// Account ID.
    pub account_id: Option<String>,
}

/// Secure auth data wrapper for runtime use.
pub struct SecureAuthData {
    /// Authentication mode.
    pub mode: AuthMode,
    /// API key (protected in memory).
    api_key: Option<SecretString>,
    /// Access token (protected in memory).
    access_token: Option<SecretString>,
    /// Refresh token (protected in memory).
    refresh_token: Option<SecretString>,
    /// Token expiration timestamp.
    pub expires_at: Option<i64>,
    /// Account ID.
    pub account_id: Option<String>,
}

impl SecureAuthData {
    /// Create new secure auth data with API key.
    pub fn with_api_key(api_key: String) -> Self {
        Self {
            mode: AuthMode::ApiKey,
            api_key: Some(SecretString::from(api_key)),
            access_token: None,
            refresh_token: None,
            expires_at: None,
            account_id: None,
        }
    }

    /// Create new secure auth data with OAuth tokens.
    pub fn with_oauth(
        access_token: String,
        refresh_token: Option<String>,
        expires_at: Option<i64>,
    ) -> Self {
        Self {
            mode: AuthMode::OAuth,
            api_key: None,
            access_token: Some(SecretString::from(access_token)),
            refresh_token: refresh_token.map(SecretString::from),
            expires_at,
            account_id: None,
        }
    }

    /// Check if the token is expired.
    pub fn is_expired(&self) -> bool {
        match self.expires_at {
            Some(expires_at) => {
                let now = chrono::Utc::now().timestamp();
                now >= expires_at
            }
            None => false,
        }
    }

    /// Check if the token expires within the given threshold (in seconds).
    pub fn expires_soon(&self, threshold_secs: i64) -> bool {
        match self.expires_at {
            Some(expires_at) => {
                let now = chrono::Utc::now().timestamp();
                expires_at - now < threshold_secs
            }
            None => false,
        }
    }

    /// Get the time remaining until token expiry in seconds.
    /// Returns None if no expiration is set.
    pub fn time_until_expiry(&self) -> Option<i64> {
        self.expires_at
            .map(|exp| exp - chrono::Utc::now().timestamp())
    }

    /// Get the current token (exposes the secret - use sparingly).
    pub fn get_token(&self) -> Option<&str> {
        match self.mode {
            AuthMode::ApiKey => self.api_key.as_ref().map(|s| s.expose_secret().as_ref()),
            AuthMode::OAuth => self
                .access_token
                .as_ref()
                .map(|s| s.expose_secret().as_ref()),
        }
    }

    /// Get the refresh token if available.
    pub fn get_refresh_token(&self) -> Option<&str> {
        self.refresh_token
            .as_ref()
            .map(|s| s.expose_secret().as_ref())
    }

    /// Convert to metadata for storage.
    pub fn to_metadata(&self) -> AuthData {
        AuthData {
            mode: self.mode,
            has_api_key: self.api_key.is_some(),
            has_access_token: self.access_token.is_some(),
            has_refresh_token: self.refresh_token.is_some(),
            expires_at: self.expires_at,
            account_id: self.account_id.clone(),
        }
    }
}

impl AuthData {
    /// Create new auth data with API key (legacy compatibility).
    pub fn with_api_key(api_key: String) -> Self {
        // This is for migration - actual key stored separately
        let _ = api_key;
        Self {
            mode: AuthMode::ApiKey,
            has_api_key: true,
            has_access_token: false,
            has_refresh_token: false,
            expires_at: None,
            account_id: None,
        }
    }

    /// Create new auth data with OAuth tokens (legacy compatibility).
    pub fn with_oauth(
        _access_token: String,
        refresh_token: Option<String>,
        expires_at: Option<i64>,
    ) -> Self {
        Self {
            mode: AuthMode::OAuth,
            has_api_key: false,
            has_access_token: true,
            has_refresh_token: refresh_token.is_some(),
            expires_at,
            account_id: None,
        }
    }

    /// Check if the token is expired.
    pub fn is_expired(&self) -> bool {
        match self.expires_at {
            Some(expires_at) => {
                let now = chrono::Utc::now().timestamp();
                now >= expires_at
            }
            None => false,
        }
    }

    /// Get the current token - returns None as actual tokens are in keyring.
    pub fn get_token(&self) -> Option<&str> {
        // Actual tokens are stored in keyring, not in AuthData
        None
    }
}

/// Credential store mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CredentialsStoreMode {
    /// Store credentials in the keyring (preferred).
    #[default]
    Keyring,
    /// Store credentials in an encrypted file.
    EncryptedFile,
    /// Legacy: Store credentials in a file (deprecated).
    File,
}

/// Load authentication data from storage.
pub fn load_auth(cortex_home: &Path, mode: CredentialsStoreMode) -> Result<Option<SecureAuthData>> {
    match mode {
        CredentialsStoreMode::Keyring => load_from_keyring(),
        CredentialsStoreMode::EncryptedFile => load_from_encrypted_file(cortex_home),
        CredentialsStoreMode::File => load_from_file_legacy(cortex_home),
    }
}

/// Save authentication data to storage.
pub fn save_auth(
    cortex_home: &Path,
    data: &SecureAuthData,
    mode: CredentialsStoreMode,
) -> Result<()> {
    match mode {
        CredentialsStoreMode::Keyring => save_to_keyring(data),
        CredentialsStoreMode::EncryptedFile => save_to_encrypted_file(cortex_home, data),
        CredentialsStoreMode::File => save_to_file_legacy(cortex_home, data),
    }
}

/// Delete authentication data from storage.
pub fn delete_auth(cortex_home: &Path, mode: CredentialsStoreMode) -> Result<bool> {
    match mode {
        CredentialsStoreMode::Keyring => delete_from_keyring(),
        CredentialsStoreMode::EncryptedFile => delete_from_encrypted_file(cortex_home),
        CredentialsStoreMode::File => delete_from_file_legacy(cortex_home),
    }
}

/// Login with API key (stores securely).
pub fn login_with_api_key(
    cortex_home: &Path,
    api_key: &str,
    mode: CredentialsStoreMode,
) -> Result<()> {
    let data = SecureAuthData::with_api_key(api_key.to_string());
    save_auth(cortex_home, &data, mode)?;
    Ok(())
}

/// Logout and remove stored credentials.
pub fn logout(cortex_home: &Path, mode: CredentialsStoreMode) -> Result<bool> {
    delete_auth(cortex_home, mode)
}

/// Logout and remove stored credentials from all storage locations.
///
/// This function clears credentials from all possible storage locations:
/// - System keyring
/// - Encrypted file
/// - Legacy file
///
/// This should be used when credentials were saved with `save_auth_with_fallback`,
/// as the fallback mechanism may have stored credentials in encrypted file
/// when keyring was unavailable.
///
/// Returns true if any credentials were deleted.
pub fn logout_with_fallback(cortex_home: &Path) -> Result<bool> {
    let mut deleted = false;

    // Try to delete from keyring
    match delete_from_keyring() {
        Ok(true) => {
            tracing::debug!("Deleted credentials from keyring");
            deleted = true;
        }
        Ok(false) => {
            tracing::debug!("No credentials in keyring to delete");
        }
        Err(e) => {
            tracing::debug!(error = %e, "Failed to delete from keyring (may not exist)");
        }
    }

    // Try to delete from encrypted file
    match delete_from_encrypted_file(cortex_home) {
        Ok(true) => {
            tracing::debug!("Deleted credentials from encrypted file");
            deleted = true;
        }
        Ok(false) => {
            tracing::debug!("No encrypted credentials file to delete");
        }
        Err(e) => {
            tracing::debug!(error = %e, "Failed to delete encrypted file (may not exist)");
        }
    }

    // Try to delete from legacy file
    match delete_from_file_legacy(cortex_home) {
        Ok(true) => {
            tracing::info!("Deleted credentials from legacy file");
            deleted = true;
        }
        Ok(false) => {
            tracing::debug!("No legacy credentials file to delete");
        }
        Err(e) => {
            tracing::debug!(error = %e, "Failed to delete legacy file (may not exist)");
        }
    }

    Ok(deleted)
}

/// Save authentication data with automatic fallback.
///
/// Tries keyring first, falls back to encrypted file if keyring fails.
/// Returns the storage mode that was actually used.
///
/// **Important**: Before saving to a new storage location, this function clears
/// credentials from ALL other storage locations to prevent stale data from being
/// loaded on subsequent authentication checks.
///
/// # Windows Note
/// On Windows, the Credential Manager has a 2560-byte limit per credential.
/// Large OAuth tokens are automatically split into chunks. If chunking still
/// fails (e.g., due to permissions), the function falls back to encrypted file storage.
pub fn save_auth_with_fallback(
    cortex_home: &Path,
    data: &SecureAuthData,
) -> Result<CredentialsStoreMode> {
    tracing::debug!(
        mode = ?data.mode,
        cortex_home = %cortex_home.display(),
        "Attempting to save credentials with fallback support"
    );

    // IMPORTANT: Clear ALL existing credentials from all storage locations before saving.
    // This prevents stale/expired tokens from being loaded from other storage locations
    // on subsequent authentication checks.
    tracing::debug!("Clearing existing credentials from all storage locations before saving");
    clear_all_auth_storage(cortex_home);

    // Try keyring first
    match save_to_keyring(data) {
        Ok(()) => {
            tracing::info!("Credentials saved to system keyring successfully");
            return Ok(CredentialsStoreMode::Keyring);
        }
        Err(e) => {
            // Log detailed error for debugging
            tracing::warn!(
                error = %e,
                error_debug = ?e,
                "Keyring save failed, will attempt encrypted file fallback"
            );

            // On Windows, provide more specific guidance
            #[cfg(target_os = "windows")]
            tracing::info!(
                "Windows Credential Manager may have failed due to permissions or size limits. \
                 Trying encrypted file storage as fallback."
            );
        }
    }

    // Fallback to encrypted file
    tracing::debug!(
        path = %cortex_home.display(),
        "Attempting encrypted file storage fallback"
    );

    match save_to_encrypted_file(cortex_home, data) {
        Ok(()) => {
            tracing::info!(
                path = %cortex_home.display(),
                "Credentials saved to encrypted file (keyring unavailable)"
            );
            return Ok(CredentialsStoreMode::EncryptedFile);
        }
        Err(e) => {
            tracing::error!(
                error = %e,
                error_debug = ?e,
                path = %cortex_home.display(),
                "Failed to save to encrypted file"
            );
        }
    }

    // Both failed - provide helpful error message
    let error_msg = format!(
        "Failed to save credentials. Both keyring and encrypted file storage failed.\n\
         \n\
         Possible solutions:\n\
         1. Set CORTEX_API_KEY environment variable instead\n\
         2. On Windows: Run as administrator or check Credential Manager permissions\n\
         3. On Linux: Install and start a secret service (gnome-keyring, kwallet)\n\
         4. Ensure {} directory exists and is writable\n\
         \n\
         For CI/CD environments, use: export CORTEX_API_KEY=your-api-key\n\
         \n\
         Run with --log-level trace for detailed error information.",
        cortex_home.display()
    );

    tracing::error!("{}", error_msg);
    Err(anyhow::anyhow!("{}", error_msg))
}

/// Clear credentials from all storage locations (keyring, encrypted file, legacy file).
///
/// This is used internally before saving new credentials to ensure no stale data
/// remains in other storage locations.
///
/// Errors are logged but not propagated since this is a best-effort cleanup.
fn clear_all_auth_storage(cortex_home: &Path) {
    // Clear keyring (ignore errors - it might not exist or be unavailable)
    if let Err(e) = delete_from_keyring() {
        tracing::debug!(error = %e, "Failed to clear keyring (may not exist)");
    }

    // Clear encrypted file (ignore errors - it might not exist)
    if let Err(e) = delete_from_encrypted_file(cortex_home) {
        tracing::debug!(error = %e, "Failed to clear encrypted file (may not exist)");
    }

    // Clear legacy file (ignore errors - it might not exist)
    if let Err(e) = delete_from_file_legacy(cortex_home) {
        tracing::debug!(error = %e, "Failed to clear legacy file (may not exist)");
    }
}

/// Load authentication data with automatic fallback.
///
/// Tries keyring first, then encrypted file, then legacy file.
pub fn load_auth_with_fallback(cortex_home: &Path) -> Result<Option<SecureAuthData>> {
    // Try keyring first (both new and legacy service names)
    match load_from_keyring() {
        Ok(Some(auth)) => {
            tracing::debug!("Loaded credentials from keyring");
            return Ok(Some(auth));
        }
        Ok(None) => {
            tracing::debug!("No credentials in keyring");
        }
        Err(e) => {
            tracing::debug!(error = %e, "Keyring access failed, trying fallbacks");
        }
    }

    // Try encrypted file
    match load_from_encrypted_file(cortex_home) {
        Ok(Some(auth)) => {
            tracing::debug!("Loaded credentials from encrypted file");
            return Ok(Some(auth));
        }
        Ok(None) => {}
        Err(e) => {
            tracing::debug!(error = %e, "Encrypted file load failed");
        }
    }

    // Try legacy file (for migration)
    match load_from_file_legacy(cortex_home) {
        Ok(Some(auth)) => {
            tracing::info!(
                "Found legacy credentials, consider re-logging to migrate to secure storage"
            );
            return Ok(Some(auth));
        }
        Ok(None) => {}
        Err(e) => {
            tracing::debug!(error = %e, "Legacy file load failed");
        }
    }

    Ok(None)
}

// === Keyring storage (secure) ===

/// Keyring keys for different credential types.
const KEYRING_KEY_API: &str = "api_key";
const KEYRING_KEY_ACCESS: &str = "access_token";
const KEYRING_KEY_REFRESH: &str = "refresh_token";
const KEYRING_KEY_METADATA: &str = "metadata";

/// Windows Credential Manager has a BLOB size limit of 2560 bytes.
/// We use a smaller chunk size to be safe and account for encoding overhead.
/// See: https://learn.microsoft.com/en-us/windows/win32/api/wincred/ns-wincred-credentiala
#[cfg(target_os = "windows")]
const WINDOWS_CREDENTIAL_CHUNK_SIZE: usize = 2400;

/// Maximum number of chunks we support (allows up to ~24KB tokens which is more than enough)
#[cfg(target_os = "windows")]
const MAX_CREDENTIAL_CHUNKS: usize = 10;

fn get_keyring_entry(account: &str) -> Result<keyring::Entry> {
    keyring::Entry::new(KEYRING_SERVICE, account).context("Failed to access keyring")
}

/// Windows-specific: Save a potentially large credential by splitting into chunks.
///
/// Windows Credential Manager has a hard limit of 2560 bytes per credential BLOB.
/// JWT tokens from OAuth can exceed this limit. This function splits large
/// credentials into multiple keyring entries and stores the chunk count in
/// a separate entry for reconstruction.
#[cfg(target_os = "windows")]
fn save_credential_chunked(base_key: &str, value: &str) -> Result<()> {
    let value_bytes = value.as_bytes();
    let total_len = value_bytes.len();

    // If it fits in a single chunk, store directly
    if total_len <= WINDOWS_CREDENTIAL_CHUNK_SIZE {
        tracing::debug!(
            key = base_key,
            size = total_len,
            "Storing credential directly (within size limit)"
        );
        get_keyring_entry(base_key)?
            .set_password(value)
            .with_context(|| format!("Failed to save {} to keyring", base_key))?;

        // Clean up any old chunk entries that might exist
        delete_credential_chunks(base_key)?;
        return Ok(());
    }

    // Calculate number of chunks needed
    let num_chunks =
        (total_len + WINDOWS_CREDENTIAL_CHUNK_SIZE - 1) / WINDOWS_CREDENTIAL_CHUNK_SIZE;

    if num_chunks > MAX_CREDENTIAL_CHUNKS {
        return Err(anyhow::anyhow!(
            "Credential too large: {} bytes requires {} chunks, max is {}",
            total_len,
            num_chunks,
            MAX_CREDENTIAL_CHUNKS
        ));
    }

    tracing::debug!(
        key = base_key,
        size = total_len,
        chunks = num_chunks,
        "Splitting large credential into chunks for Windows Credential Manager"
    );

    // Store each chunk
    for (i, chunk) in value_bytes
        .chunks(WINDOWS_CREDENTIAL_CHUNK_SIZE)
        .enumerate()
    {
        let chunk_key = format!("{}_chunk_{}", base_key, i);
        let chunk_str = String::from_utf8_lossy(chunk);

        get_keyring_entry(&chunk_key)?
            .set_password(&chunk_str)
            .with_context(|| format!("Failed to save chunk {} of {} to keyring", i, base_key))?;
    }

    // Store chunk metadata (count) in the base key
    let chunk_info = format!("__chunked__:{}", num_chunks);
    get_keyring_entry(base_key)?
        .set_password(&chunk_info)
        .with_context(|| format!("Failed to save chunk metadata for {} to keyring", base_key))?;

    // Clean up any extra old chunks that might exist from previous saves
    for i in num_chunks..MAX_CREDENTIAL_CHUNKS {
        let chunk_key = format!("{}_chunk_{}", base_key, i);
        if let Ok(entry) = get_keyring_entry(&chunk_key) {
            let _ = entry.delete_credential();
        }
    }

    Ok(())
}

/// Windows-specific: Load a potentially chunked credential.
#[cfg(target_os = "windows")]
fn load_credential_chunked(base_key: &str) -> Result<Option<String>> {
    let entry = get_keyring_entry(base_key)?;

    match entry.get_password() {
        Ok(value) => {
            // Check if this is chunk metadata
            if let Some(chunk_count_str) = value.strip_prefix("__chunked__:") {
                let num_chunks: usize = chunk_count_str
                    .parse()
                    .with_context(|| format!("Invalid chunk count for {}", base_key))?;

                tracing::debug!(
                    key = base_key,
                    chunks = num_chunks,
                    "Loading chunked credential from Windows Credential Manager"
                );

                // Reconstruct from chunks
                let mut full_value = String::new();
                for i in 0..num_chunks {
                    let chunk_key = format!("{}_chunk_{}", base_key, i);
                    let chunk_entry = get_keyring_entry(&chunk_key)?;
                    let chunk = chunk_entry
                        .get_password()
                        .with_context(|| format!("Failed to load chunk {} of {}", i, base_key))?;
                    full_value.push_str(&chunk);
                }

                Ok(Some(full_value))
            } else {
                // Regular non-chunked value
                Ok(Some(value))
            }
        }
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(anyhow::anyhow!("Keyring error loading {}: {}", base_key, e)),
    }
}

/// Windows-specific: Delete a credential and all its chunks.
#[cfg(target_os = "windows")]
fn delete_credential_chunked(base_key: &str) -> Result<bool> {
    let mut deleted = false;

    // Delete all possible chunks
    deleted |= delete_credential_chunks(base_key)?;

    // Delete the base entry
    if let Ok(entry) = get_keyring_entry(base_key) {
        match entry.delete_credential() {
            Ok(()) => deleted = true,
            Err(keyring::Error::NoEntry) => {}
            Err(e) => {
                return Err(anyhow::anyhow!(
                    "Keyring error deleting {}: {}",
                    base_key,
                    e
                ));
            }
        }
    }

    Ok(deleted)
}

/// Windows-specific: Delete all chunk entries for a credential.
#[cfg(target_os = "windows")]
fn delete_credential_chunks(base_key: &str) -> Result<bool> {
    let mut deleted = false;

    for i in 0..MAX_CREDENTIAL_CHUNKS {
        let chunk_key = format!("{}_chunk_{}", base_key, i);
        if let Ok(entry) = get_keyring_entry(&chunk_key) {
            match entry.delete_credential() {
                Ok(()) => deleted = true,
                Err(keyring::Error::NoEntry) => {}
                Err(e) => {
                    tracing::debug!(
                        key = chunk_key,
                        error = %e,
                        "Failed to delete chunk (may not exist)"
                    );
                }
            }
        }
    }

    Ok(deleted)
}

/// Non-Windows: Save credential directly (no size limit issues).
#[cfg(not(target_os = "windows"))]
fn save_credential_chunked(base_key: &str, value: &str) -> Result<()> {
    get_keyring_entry(base_key)?
        .set_password(value)
        .with_context(|| format!("Failed to save {} to keyring", base_key))
}

/// Non-Windows: Load credential directly.
#[cfg(not(target_os = "windows"))]
fn load_credential_chunked(base_key: &str) -> Result<Option<String>> {
    let entry = get_keyring_entry(base_key)?;
    match entry.get_password() {
        Ok(value) => Ok(Some(value)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(anyhow::anyhow!("Keyring error loading {}: {}", base_key, e)),
    }
}

/// Non-Windows: Delete credential directly.
#[cfg(not(target_os = "windows"))]
fn delete_credential_chunked(base_key: &str) -> Result<bool> {
    if let Ok(entry) = get_keyring_entry(base_key) {
        match entry.delete_credential() {
            Ok(()) => return Ok(true),
            Err(keyring::Error::NoEntry) => return Ok(false),
            Err(e) => {
                return Err(anyhow::anyhow!(
                    "Keyring error deleting {}: {}",
                    base_key,
                    e
                ));
            }
        }
    }
    Ok(false)
}

/// Load authentication data from the system keyring.
///
/// On Windows, this function handles credentials that may have been split into
/// multiple chunks due to the 2560-byte BLOB size limit in Windows Credential Manager.
pub fn load_from_keyring() -> Result<Option<SecureAuthData>> {
    // Load metadata first (metadata is always small enough to fit in a single entry)
    let metadata_entry = get_keyring_entry(KEYRING_KEY_METADATA)?;

    let metadata: AuthData = match metadata_entry.get_password() {
        Ok(json) => serde_json::from_str(&json).context("Failed to parse auth metadata")?,
        Err(keyring::Error::NoEntry) => return Ok(None),
        Err(e) => return Err(anyhow::anyhow!("Keyring error: {e}")),
    };

    // Load actual secrets based on metadata (using chunked loading for Windows compatibility)
    let api_key = if metadata.has_api_key {
        match load_credential_chunked(KEYRING_KEY_API) {
            Ok(Some(key)) => Some(SecretString::from(key)),
            Ok(None) | Err(_) => None,
        }
    } else {
        None
    };

    let access_token = if metadata.has_access_token {
        match load_credential_chunked(KEYRING_KEY_ACCESS) {
            Ok(Some(token)) => Some(SecretString::from(token)),
            Ok(None) | Err(_) => None,
        }
    } else {
        None
    };

    let refresh_token = if metadata.has_refresh_token {
        match load_credential_chunked(KEYRING_KEY_REFRESH) {
            Ok(Some(token)) => Some(SecretString::from(token)),
            Ok(None) | Err(_) => None,
        }
    } else {
        None
    };

    Ok(Some(SecureAuthData {
        mode: metadata.mode,
        api_key,
        access_token,
        refresh_token,
        expires_at: metadata.expires_at,
        account_id: metadata.account_id,
    }))
}

/// Save authentication data to the system keyring.
///
/// On Windows, this function automatically splits large credentials (like OAuth JWT tokens)
/// into multiple chunks to work around the 2560-byte BLOB size limit in Windows Credential Manager.
fn save_to_keyring(data: &SecureAuthData) -> Result<()> {
    tracing::debug!(
        mode = ?data.mode,
        has_api_key = data.api_key.is_some(),
        has_access_token = data.access_token.is_some(),
        has_refresh_token = data.refresh_token.is_some(),
        "Attempting to save credentials to system keyring"
    );

    // Save secrets (using chunked saving for Windows compatibility)
    if let Some(ref api_key) = data.api_key {
        let key_len = api_key.expose_secret().len();
        tracing::debug!(key = KEYRING_KEY_API, size = key_len, "Saving API key");
        save_credential_chunked(KEYRING_KEY_API, api_key.expose_secret())
            .context("Failed to save API key to keyring")?;
        tracing::debug!(key = KEYRING_KEY_API, "API key saved successfully");
    }

    if let Some(ref access_token) = data.access_token {
        let token_len = access_token.expose_secret().len();
        tracing::debug!(
            key = KEYRING_KEY_ACCESS,
            size = token_len,
            "Saving access token"
        );
        save_credential_chunked(KEYRING_KEY_ACCESS, access_token.expose_secret())
            .context("Failed to save access token to keyring")?;
        tracing::debug!(key = KEYRING_KEY_ACCESS, "Access token saved successfully");
    }

    if let Some(ref refresh_token) = data.refresh_token {
        let token_len = refresh_token.expose_secret().len();
        tracing::debug!(
            key = KEYRING_KEY_REFRESH,
            size = token_len,
            "Saving refresh token"
        );
        save_credential_chunked(KEYRING_KEY_REFRESH, refresh_token.expose_secret())
            .context("Failed to save refresh token to keyring")?;
        tracing::debug!(
            key = KEYRING_KEY_REFRESH,
            "Refresh token saved successfully"
        );
    }

    // Save metadata (always small enough to fit in a single entry)
    let metadata = data.to_metadata();
    let metadata_json = serde_json::to_string(&metadata).context("Failed to serialize metadata")?;
    tracing::debug!(
        key = KEYRING_KEY_METADATA,
        size = metadata_json.len(),
        "Saving metadata"
    );

    get_keyring_entry(KEYRING_KEY_METADATA)?
        .set_password(&metadata_json)
        .context("Failed to save metadata to keyring")?;

    tracing::debug!("All credentials saved successfully to keyring");
    Ok(())
}

/// Delete authentication data from the system keyring.
///
/// On Windows, this function also cleans up any chunk entries that may have been
/// created for large credentials.
fn delete_from_keyring() -> Result<bool> {
    let mut deleted = false;

    // Delete all keyring entries (using chunked deletion for Windows compatibility)
    // This ensures any chunk entries are also cleaned up
    for key in &[KEYRING_KEY_API, KEYRING_KEY_ACCESS, KEYRING_KEY_REFRESH] {
        deleted |= delete_credential_chunked(key)?;
    }

    // Delete metadata (always a single entry)
    if let Ok(entry) = get_keyring_entry(KEYRING_KEY_METADATA) {
        match entry.delete_credential() {
            Ok(()) => deleted = true,
            Err(keyring::Error::NoEntry) => {}
            Err(e) => return Err(anyhow::anyhow!("Keyring error: {e}")),
        }
    }

    Ok(deleted)
}

// === Encrypted file storage ===

use aes_gcm::{
    Aes256Gcm, KeyInit, Nonce,
    aead::{Aead, OsRng, rand_core::RngCore},
};

const ENCRYPTED_AUTH_FILE: &str = "auth.enc";
const NONCE_SIZE: usize = 12;
const KEY_SIZE: usize = 32;

/// Generate encryption key from machine-specific entropy.
/// This removes the circular dependency on keyring for encrypted file mode.
fn get_machine_derived_key() -> Result<[u8; KEY_SIZE]> {
    use sha2::{Digest, Sha256};

    let mut hasher = Sha256::new();

    // Machine ID (Linux) or fallback
    #[cfg(target_os = "linux")]
    {
        if let Ok(id) = std::fs::read_to_string("/etc/machine-id") {
            hasher.update(id.trim().as_bytes());
        } else if let Ok(id) = std::fs::read_to_string("/var/lib/dbus/machine-id") {
            hasher.update(id.trim().as_bytes());
        }
    }

    // Hostname
    if let Ok(hostname) = hostname::get() {
        hasher.update(hostname.as_encoded_bytes());
    }

    // User ID (Unix) or username (Windows)
    #[cfg(unix)]
    {
        hasher.update(unsafe { libc::getuid() }.to_le_bytes());
    }
    #[cfg(windows)]
    {
        if let Ok(user) = std::env::var("USERNAME") {
            hasher.update(user.as_bytes());
        }
    }

    // Home directory path as additional entropy
    if let Some(home) = dirs::home_dir() {
        hasher.update(home.to_string_lossy().as_bytes());
    }

    // Application-specific salt
    hasher.update(b"cortex-cli-credential-encryption-v1-machine-key");

    let result = hasher.finalize();
    let mut key = [0u8; KEY_SIZE];
    key.copy_from_slice(&result);
    Ok(key)
}

/// Get encryption key - uses machine-derived key (no keyring dependency).
fn get_encryption_key() -> Result<[u8; KEY_SIZE]> {
    get_machine_derived_key()
}

fn encrypted_auth_path(cortex_home: &Path) -> std::path::PathBuf {
    cortex_home.join(ENCRYPTED_AUTH_FILE)
}

fn load_from_encrypted_file(cortex_home: &Path) -> Result<Option<SecureAuthData>> {
    let path = encrypted_auth_path(cortex_home);

    if !path.exists() {
        return Ok(None);
    }

    let encrypted_data = std::fs::read(&path)
        .with_context(|| format!("Failed to read encrypted auth file: {}", path.display()))?;

    if encrypted_data.len() < NONCE_SIZE {
        return Err(anyhow::anyhow!("Invalid encrypted auth file"));
    }

    // Extract nonce and ciphertext
    let nonce_bytes = &encrypted_data[..NONCE_SIZE];
    let ciphertext = &encrypted_data[NONCE_SIZE..];

    // Get encryption key
    let key = get_encryption_key()?;

    // Decrypt
    let cipher =
        Aes256Gcm::new_from_slice(&key).map_err(|e| anyhow::anyhow!("Cipher init failed: {e}"))?;
    let nonce = Nonce::from_slice(nonce_bytes);

    let plaintext = cipher
        .decrypt(nonce, ciphertext)
        .map_err(|e| anyhow::anyhow!("Decryption failed: {e}"))?;

    let mut json_str = String::from_utf8(plaintext).context("Invalid UTF-8 in decrypted data")?;

    // Parse the stored data
    let stored: StoredSecureAuth =
        serde_json::from_str(&json_str).context("Failed to parse decrypted auth data")?;

    // Clear the plaintext from memory
    json_str.zeroize();

    Ok(Some(SecureAuthData {
        mode: stored.mode,
        api_key: stored.api_key.map(SecretString::from),
        access_token: stored.access_token.map(SecretString::from),
        refresh_token: stored.refresh_token.map(SecretString::from),
        expires_at: stored.expires_at,
        account_id: stored.account_id,
    }))
}

fn save_to_encrypted_file(cortex_home: &Path, data: &SecureAuthData) -> Result<()> {
    let path = encrypted_auth_path(cortex_home);

    // Create directory if needed
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("Failed to create directory: {}", parent.display()))?;
    }

    // Convert to storable format
    let stored = StoredSecureAuth {
        mode: data.mode,
        api_key: data.api_key.as_ref().map(|s| s.expose_secret().to_string()),
        access_token: data
            .access_token
            .as_ref()
            .map(|s| s.expose_secret().to_string()),
        refresh_token: data
            .refresh_token
            .as_ref()
            .map(|s| s.expose_secret().to_string()),
        expires_at: data.expires_at,
        account_id: data.account_id.clone(),
    };

    let mut json = serde_json::to_string(&stored).context("Failed to serialize auth data")?;

    // Get encryption key
    let key = get_encryption_key()?;

    // Generate nonce
    let mut nonce_bytes = [0u8; NONCE_SIZE];
    OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);

    // Encrypt
    let cipher =
        Aes256Gcm::new_from_slice(&key).map_err(|e| anyhow::anyhow!("Cipher init failed: {e}"))?;

    let ciphertext = cipher
        .encrypt(nonce, json.as_bytes())
        .map_err(|e| anyhow::anyhow!("Encryption failed: {e}"))?;

    // Clear plaintext
    json.zeroize();

    // Write nonce + ciphertext
    let mut output = Vec::with_capacity(NONCE_SIZE + ciphertext.len());
    output.extend_from_slice(&nonce_bytes);
    output.extend_from_slice(&ciphertext);

    std::fs::write(&path, &output)
        .with_context(|| format!("Failed to write encrypted auth file: {}", path.display()))?;

    // Set restrictive permissions
    set_file_permissions(&path)?;

    Ok(())
}

fn delete_from_encrypted_file(cortex_home: &Path) -> Result<bool> {
    let path = encrypted_auth_path(cortex_home);

    if !path.exists() {
        return Ok(false);
    }

    // Overwrite with random data before deleting (secure deletion)
    if let Ok(metadata) = std::fs::metadata(&path) {
        let size = metadata.len() as usize;
        let mut random_data = vec![0u8; size];
        OsRng.fill_bytes(&mut random_data);
        let _ = std::fs::write(&path, &random_data);
    }

    std::fs::remove_file(&path)
        .with_context(|| format!("Failed to delete encrypted auth file: {}", path.display()))?;

    Ok(true)
}

/// Stored secure auth data format.
#[derive(serde::Serialize, serde::Deserialize)]
struct StoredSecureAuth {
    mode: AuthMode,
    #[serde(skip_serializing_if = "Option::is_none")]
    api_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    access_token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    refresh_token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    expires_at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    account_id: Option<String>,
}

// === Legacy file storage (deprecated) ===

fn auth_file_path(cortex_home: &Path) -> std::path::PathBuf {
    cortex_home.join("auth.json")
}

fn load_from_file_legacy(cortex_home: &Path) -> Result<Option<SecureAuthData>> {
    let path = auth_file_path(cortex_home);

    if !path.exists() {
        return Ok(None);
    }

    tracing::warn!(
        "Loading from legacy unencrypted auth.json - please re-login to migrate to secure storage"
    );

    let content = std::fs::read_to_string(&path)
        .with_context(|| format!("Failed to read auth file: {}", path.display()))?;

    let legacy: LegacyAuthData =
        serde_json::from_str(&content).context("Failed to parse legacy auth data")?;

    Ok(Some(SecureAuthData {
        mode: legacy.mode,
        api_key: legacy.api_key.map(SecretString::from),
        access_token: legacy.access_token.map(SecretString::from),
        refresh_token: legacy.refresh_token.map(SecretString::from),
        expires_at: legacy.expires_at,
        account_id: legacy.account_id,
    }))
}

fn save_to_file_legacy(cortex_home: &Path, data: &SecureAuthData) -> Result<()> {
    tracing::warn!("Saving to legacy unencrypted auth.json - this is deprecated");

    let path = auth_file_path(cortex_home);

    // Create directory if needed
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("Failed to create directory: {}", parent.display()))?;
    }

    let legacy = LegacyAuthData {
        mode: data.mode,
        api_key: data.api_key.as_ref().map(|s| s.expose_secret().to_string()),
        access_token: data
            .access_token
            .as_ref()
            .map(|s| s.expose_secret().to_string()),
        refresh_token: data
            .refresh_token
            .as_ref()
            .map(|s| s.expose_secret().to_string()),
        expires_at: data.expires_at,
        account_id: data.account_id.clone(),
    };

    let json = serde_json::to_string_pretty(&legacy).context("Failed to serialize auth data")?;

    std::fs::write(&path, json)
        .with_context(|| format!("Failed to write auth file: {}", path.display()))?;

    // Set restrictive permissions
    set_file_permissions(&path)?;

    Ok(())
}

fn delete_from_file_legacy(cortex_home: &Path) -> Result<bool> {
    let path = auth_file_path(cortex_home);

    if !path.exists() {
        return Ok(false);
    }

    std::fs::remove_file(&path)
        .with_context(|| format!("Failed to delete auth file: {}", path.display()))?;

    Ok(true)
}

/// Legacy auth data format for migration.
#[derive(serde::Serialize, serde::Deserialize)]
struct LegacyAuthData {
    mode: AuthMode,
    #[serde(skip_serializing_if = "Option::is_none")]
    api_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    access_token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    refresh_token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    expires_at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    account_id: Option<String>,
}

/// Set restrictive file permissions (0600 on Unix).
fn set_file_permissions(path: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = std::fs::Permissions::from_mode(0o600);
        std::fs::set_permissions(path, perms)
            .with_context(|| format!("Failed to set permissions on {}", path.display()))?;
    }

    #[cfg(not(unix))]
    {
        let _ = path; // Suppress unused warning on Windows
    }

    Ok(())
}

/// Mask an API key for safe display.
pub fn safe_format_key(key: &str) -> String {
    if key.len() <= 13 {
        return "***".to_string();
    }
    let prefix = &key[..8];
    let suffix = &key[key.len() - 5..];
    format!("{prefix}***{suffix}")
}

/// Migrate from legacy storage to secure storage.
pub fn migrate_to_secure_storage(cortex_home: &Path) -> Result<bool> {
    // Try to load from legacy file
    if let Ok(Some(data)) = load_from_file_legacy(cortex_home) {
        // Save to keyring (primary secure storage)
        save_to_keyring(&data)?;

        // Delete legacy file (secure deletion)
        let legacy_path = auth_file_path(cortex_home);
        if legacy_path.exists() {
            // Overwrite with random data
            if let Ok(metadata) = std::fs::metadata(&legacy_path) {
                let size = metadata.len() as usize;
                let mut random_data = vec![0u8; size];
                OsRng.fill_bytes(&mut random_data);
                let _ = std::fs::write(&legacy_path, &random_data);
            }
            std::fs::remove_file(&legacy_path)?;
        }

        tracing::info!("Migrated credentials from legacy file to secure keyring storage");
        return Ok(true);
    }

    Ok(false)
}

/// Check if valid authentication exists (without loading secrets).
///
/// This checks all storage locations (keyring, encrypted file, legacy file)
/// using the same fallback mechanism as `load_auth_with_fallback`.
/// Useful for UI status checks.
pub fn has_valid_auth() -> bool {
    // Get default cortex home for fallback loading
    let cortex_home = match dirs::home_dir() {
        Some(home) => home.join(".cortex"),
        None => return false,
    };

    match load_auth_with_fallback(&cortex_home) {
        Ok(Some(auth)) => !auth.is_expired() && auth.get_token().is_some(),
        _ => false,
    }
}

/// API base URL for token refresh.
const API_BASE_URL: &str = "https://api.cortex.foundation";

/// Refresh an expired access token using the refresh token.
///
/// Makes a synchronous HTTP call to the token refresh endpoint.
/// Returns new auth data on success, None on failure.
///
/// Uses std::thread::spawn to avoid tokio runtime conflicts when called from async context.
fn refresh_token_sync(refresh_token: &str) -> Option<SecureAuthData> {
    /// User-Agent string for HTTP requests
    const USER_AGENT: &str = concat!("cortex-cli/", env!("CARGO_PKG_VERSION"));

    let refresh_token = refresh_token.to_string();

    // Use std::thread to avoid "Cannot drop a runtime in a context where blocking is not allowed"
    // This happens when reqwest::blocking::Client is used within a tokio async context
    let handle = std::thread::spawn(move || {
        let client = reqwest::blocking::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(30))
            .build()
            .ok()?;

        let resp = client
            .post(format!("{}/auth/token/refresh", API_BASE_URL))
            .json(&serde_json::json!({"refresh_token": refresh_token}))
            .send()
            .ok()?;

        if !resp.status().is_success() {
            tracing::warn!(
                status = %resp.status(),
                "Token refresh request failed"
            );
            return None;
        }

        let json: serde_json::Value = resp.json().ok()?;

        let access_token = json.get("access_token")?.as_str()?;
        let new_refresh = json.get("refresh_token").and_then(|v| v.as_str());
        let expires_in = json
            .get("expires_in")
            .and_then(|v| v.as_i64())
            .unwrap_or(3600);

        tracing::info!("Successfully refreshed access token");

        Some(SecureAuthData {
            mode: AuthMode::OAuth,
            api_key: None,
            access_token: Some(SecretString::from(access_token.to_string())),
            refresh_token: new_refresh.map(|s| SecretString::from(s.to_string())),
            expires_at: Some(chrono::Utc::now().timestamp() + expires_in),
            account_id: None,
        })
    });

    handle.join().ok().flatten()
}

/// Load authentication token if available and valid.
///
/// Returns the token string if authentication is valid, None otherwise.
/// If the token is expired but a refresh token exists, attempts to refresh automatically.
pub fn get_auth_token() -> Option<String> {
    // Check environment variable first (highest priority for CI/CD)
    if let Ok(token) = std::env::var("CORTEX_API_KEY") {
        if !token.is_empty() {
            tracing::debug!("Using API key from CORTEX_API_KEY environment variable");
            return Some(token);
        }
    }

    // Get default cortex home for fallback loading
    let cortex_home = dirs::home_dir()?.join(".cortex");

    let auth = match load_auth_with_fallback(&cortex_home) {
        Ok(Some(auth)) => {
            tracing::debug!(
                mode = ?auth.mode,
                has_access_token = auth.access_token.is_some(),
                has_api_key = auth.api_key.is_some(),
                expires_at = ?auth.expires_at,
                is_expired = auth.is_expired(),
                "Loaded auth with fallback"
            );
            auth
        }
        Ok(None) => {
            tracing::debug!("No auth data found");
            return None;
        }
        Err(e) => {
            tracing::debug!(error = %e, "Failed to load auth");
            return None;
        }
    };

    if !auth.is_expired() {
        let token = auth.get_token();
        tracing::debug!(has_token = token.is_some(), "Token not expired, returning");
        return token.map(|s| s.to_string());
    }

    // Token is expired - attempt refresh if we have a refresh token
    if let Some(refresh_token) = auth.get_refresh_token() {
        tracing::debug!("Access token expired, attempting refresh");
        if let Some(new_auth) = refresh_token_sync(refresh_token) {
            if let Err(e) = save_to_keyring(&new_auth) {
                tracing::warn!(error = %e, "Failed to save refreshed token to keyring");
            }
            return new_auth.get_token().map(|s| s.to_string());
        }
        tracing::debug!("Token refresh failed");
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_safe_format_key_long() {
        let key = "sk-proj-1234567890ABCDE";
        assert_eq!(safe_format_key(key), "sk-proj-***ABCDE");
    }

    #[test]
    fn test_safe_format_key_short() {
        let key = "sk-proj-12345";
        assert_eq!(safe_format_key(key), "***");
    }

    #[test]
    fn test_secure_auth_data_api_key() {
        let data = SecureAuthData::with_api_key("test-key".to_string());
        assert_eq!(data.mode, AuthMode::ApiKey);
        assert_eq!(data.get_token(), Some("test-key"));
    }

    #[test]
    fn test_secure_auth_data_oauth() {
        let data =
            SecureAuthData::with_oauth("access".to_string(), Some("refresh".to_string()), None);
        assert_eq!(data.mode, AuthMode::OAuth);
        assert_eq!(data.get_token(), Some("access"));
        assert_eq!(data.get_refresh_token(), Some("refresh"));
    }

    #[test]
    fn test_auth_data_metadata() {
        let data = SecureAuthData::with_api_key("test".to_string());
        let metadata = data.to_metadata();
        assert!(metadata.has_api_key);
        assert!(!metadata.has_access_token);
    }
}
