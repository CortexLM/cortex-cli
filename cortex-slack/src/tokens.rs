//! Secure token management for Slack integration.
//!
//! Handles secure storage and retrieval of Slack tokens using the OS keychain.
//! Supports token refresh and expiration tracking.

use crate::config::{
    KEYRING_KEY_APP_TOKEN, KEYRING_KEY_BOT_TOKEN, KEYRING_KEY_METADATA, KEYRING_KEY_REFRESH_TOKEN,
    SLACK_KEYRING_SERVICE,
};
use crate::error::{SlackError, SlackResult};
use cortex_keyring_store::KeyringStore;
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};
use tracing::{debug, info, warn};

/// Slack tokens container.
#[derive(Debug, Clone)]
pub struct SlackTokens {
    /// Bot OAuth token (xoxb-...).
    bot_token: Option<SecretString>,
    /// App-level token for Socket Mode (xapp-...).
    app_token: Option<SecretString>,
    /// Refresh token for token refresh flow.
    refresh_token: Option<SecretString>,
    /// Token expiration timestamp (Unix epoch).
    pub expires_at: Option<i64>,
    /// Team/workspace ID.
    pub team_id: Option<String>,
    /// Bot user ID.
    pub bot_user_id: Option<String>,
    /// Granted scopes.
    pub scopes: Option<String>,
}

impl SlackTokens {
    /// Create new tokens with bot token.
    pub fn new(bot_token: impl Into<String>) -> Self {
        Self {
            bot_token: Some(SecretString::from(bot_token.into())),
            app_token: None,
            refresh_token: None,
            expires_at: None,
            team_id: None,
            bot_user_id: None,
            scopes: None,
        }
    }

    /// Create empty tokens.
    pub fn empty() -> Self {
        Self {
            bot_token: None,
            app_token: None,
            refresh_token: None,
            expires_at: None,
            team_id: None,
            bot_user_id: None,
            scopes: None,
        }
    }

    /// Set the bot token.
    pub fn with_bot_token(mut self, token: impl Into<String>) -> Self {
        self.bot_token = Some(SecretString::from(token.into()));
        self
    }

    /// Set the app token.
    pub fn with_app_token(mut self, token: impl Into<String>) -> Self {
        self.app_token = Some(SecretString::from(token.into()));
        self
    }

    /// Set the refresh token.
    pub fn with_refresh_token(mut self, token: impl Into<String>) -> Self {
        self.refresh_token = Some(SecretString::from(token.into()));
        self
    }

    /// Set expiration timestamp.
    pub fn with_expires_at(mut self, timestamp: i64) -> Self {
        self.expires_at = Some(timestamp);
        self
    }

    /// Set team ID.
    pub fn with_team_id(mut self, id: impl Into<String>) -> Self {
        self.team_id = Some(id.into());
        self
    }

    /// Set bot user ID.
    pub fn with_bot_user_id(mut self, id: impl Into<String>) -> Self {
        self.bot_user_id = Some(id.into());
        self
    }

    /// Set scopes.
    pub fn with_scopes(mut self, scopes: impl Into<String>) -> Self {
        self.scopes = Some(scopes.into());
        self
    }

    /// Get the bot token (exposes the secret).
    pub fn bot_token(&self) -> Option<&str> {
        self.bot_token.as_ref().map(|s| s.expose_secret().as_ref())
    }

    /// Get the app token (exposes the secret).
    pub fn app_token(&self) -> Option<&str> {
        self.app_token.as_ref().map(|s| s.expose_secret().as_ref())
    }

    /// Get the refresh token (exposes the secret).
    pub fn refresh_token(&self) -> Option<&str> {
        self.refresh_token
            .as_ref()
            .map(|s| s.expose_secret().as_ref())
    }

    /// Check if bot token exists.
    pub fn has_bot_token(&self) -> bool {
        self.bot_token.is_some()
    }

    /// Check if tokens are expired.
    pub fn is_expired(&self) -> bool {
        match self.expires_at {
            Some(expires_at) => {
                let now = chrono::Utc::now().timestamp();
                now >= expires_at
            }
            None => false,
        }
    }

    /// Check if tokens expire soon (within threshold seconds).
    pub fn expires_soon(&self, threshold_secs: i64) -> bool {
        match self.expires_at {
            Some(expires_at) => {
                let now = chrono::Utc::now().timestamp();
                expires_at - now < threshold_secs
            }
            None => false,
        }
    }

    /// Get seconds until expiration, or None if no expiration.
    pub fn time_until_expiry(&self) -> Option<i64> {
        self.expires_at
            .map(|exp| exp - chrono::Utc::now().timestamp())
    }

    /// Check if refresh is possible.
    pub fn can_refresh(&self) -> bool {
        self.refresh_token.is_some()
    }

    /// Convert to serializable metadata (no secrets).
    pub fn to_metadata(&self) -> TokenMetadata {
        TokenMetadata {
            has_bot_token: self.bot_token.is_some(),
            has_app_token: self.app_token.is_some(),
            has_refresh_token: self.refresh_token.is_some(),
            expires_at: self.expires_at,
            team_id: self.team_id.clone(),
            bot_user_id: self.bot_user_id.clone(),
            scopes: self.scopes.clone(),
        }
    }
}

/// Serializable token metadata (no secrets).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenMetadata {
    pub has_bot_token: bool,
    pub has_app_token: bool,
    pub has_refresh_token: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub team_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bot_user_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scopes: Option<String>,
}

/// Token manager for secure storage operations.
pub struct TokenManager {
    store: KeyringStore,
}

impl TokenManager {
    /// Create a new token manager.
    pub fn new() -> Self {
        Self {
            store: KeyringStore::with_service(SLACK_KEYRING_SERVICE),
        }
    }

    /// Save tokens to secure storage.
    pub fn save(&self, tokens: &SlackTokens) -> SlackResult<()> {
        debug!("Saving Slack tokens to keyring");

        // Save bot token
        if let Some(ref token) = tokens.bot_token {
            self.store
                .set(KEYRING_KEY_BOT_TOKEN, token.expose_secret())
                .map_err(SlackError::from)?;
            debug!("Saved bot token to keyring");
        }

        // Save app token
        if let Some(ref token) = tokens.app_token {
            self.store
                .set(KEYRING_KEY_APP_TOKEN, token.expose_secret())
                .map_err(SlackError::from)?;
            debug!("Saved app token to keyring");
        }

        // Save refresh token
        if let Some(ref token) = tokens.refresh_token {
            self.store
                .set(KEYRING_KEY_REFRESH_TOKEN, token.expose_secret())
                .map_err(SlackError::from)?;
            debug!("Saved refresh token to keyring");
        }

        // Save metadata
        let metadata = tokens.to_metadata();
        let metadata_json = serde_json::to_string(&metadata)
            .map_err(|e| SlackError::SerializationError(e.to_string()))?;
        self.store
            .set(KEYRING_KEY_METADATA, &metadata_json)
            .map_err(SlackError::from)?;

        info!("Slack tokens saved successfully");
        Ok(())
    }

    /// Load tokens from secure storage.
    pub fn load(&self) -> SlackResult<Option<SlackTokens>> {
        debug!("Loading Slack tokens from keyring");

        // Load metadata first
        let metadata_json = match self.store.get(KEYRING_KEY_METADATA) {
            Ok(Some(json)) => json,
            Ok(None) => {
                debug!("No Slack token metadata found");
                return Ok(None);
            }
            Err(e) => {
                warn!(error = %e, "Failed to load Slack token metadata");
                return Err(SlackError::from(e));
            }
        };

        let metadata: TokenMetadata = serde_json::from_str(&metadata_json)
            .map_err(|e| SlackError::DeserializationError(e.to_string()))?;

        // Load actual tokens
        let bot_token = if metadata.has_bot_token {
            match self.store.get(KEYRING_KEY_BOT_TOKEN) {
                Ok(Some(token)) => Some(SecretString::from(token)),
                _ => None,
            }
        } else {
            None
        };

        let app_token = if metadata.has_app_token {
            match self.store.get(KEYRING_KEY_APP_TOKEN) {
                Ok(Some(token)) => Some(SecretString::from(token)),
                _ => None,
            }
        } else {
            None
        };

        let refresh_token = if metadata.has_refresh_token {
            match self.store.get(KEYRING_KEY_REFRESH_TOKEN) {
                Ok(Some(token)) => Some(SecretString::from(token)),
                _ => None,
            }
        } else {
            None
        };

        let tokens = SlackTokens {
            bot_token,
            app_token,
            refresh_token,
            expires_at: metadata.expires_at,
            team_id: metadata.team_id,
            bot_user_id: metadata.bot_user_id,
            scopes: metadata.scopes,
        };

        debug!(
            has_bot_token = tokens.has_bot_token(),
            is_expired = tokens.is_expired(),
            "Loaded Slack tokens"
        );

        Ok(Some(tokens))
    }

    /// Delete all stored tokens.
    pub fn delete(&self) -> SlackResult<bool> {
        debug!("Deleting Slack tokens from keyring");

        let mut deleted = false;

        // Delete all token entries
        for key in &[
            KEYRING_KEY_BOT_TOKEN,
            KEYRING_KEY_APP_TOKEN,
            KEYRING_KEY_REFRESH_TOKEN,
            KEYRING_KEY_METADATA,
        ] {
            match self.store.delete(key) {
                Ok(true) => {
                    deleted = true;
                    debug!(key = key, "Deleted token entry");
                }
                Ok(false) => {}
                Err(e) => {
                    warn!(key = key, error = %e, "Failed to delete token entry");
                }
            }
        }

        if deleted {
            info!("Slack tokens deleted successfully");
        } else {
            debug!("No Slack tokens found to delete");
        }

        Ok(deleted)
    }

    /// Check if tokens exist without loading them.
    pub fn exists(&self) -> SlackResult<bool> {
        self.store
            .exists(KEYRING_KEY_METADATA)
            .map_err(SlackError::from)
    }

    /// Get metadata only (no secrets loaded).
    pub fn get_metadata(&self) -> SlackResult<Option<TokenMetadata>> {
        match self.store.get(KEYRING_KEY_METADATA) {
            Ok(Some(json)) => {
                let metadata: TokenMetadata = serde_json::from_str(&json)
                    .map_err(|e| SlackError::DeserializationError(e.to_string()))?;
                Ok(Some(metadata))
            }
            Ok(None) => Ok(None),
            Err(e) => Err(SlackError::from(e)),
        }
    }

    /// Update tokens after a refresh operation.
    pub fn update_tokens(
        &self,
        new_bot_token: Option<&str>,
        new_refresh_token: Option<&str>,
        new_expires_at: Option<i64>,
    ) -> SlackResult<()> {
        // Load existing tokens
        let mut tokens = self.load()?.unwrap_or_else(SlackTokens::empty);

        // Update with new values
        if let Some(token) = new_bot_token {
            tokens = tokens.with_bot_token(token);
        }
        if let Some(token) = new_refresh_token {
            tokens = tokens.with_refresh_token(token);
        }
        if let Some(expires) = new_expires_at {
            tokens = tokens.with_expires_at(expires);
        }

        // Save updated tokens
        self.save(&tokens)?;

        info!("Slack tokens updated successfully");
        Ok(())
    }
}

impl Default for TokenManager {
    fn default() -> Self {
        Self::new()
    }
}

/// Helper function to get valid tokens, or error if not available.
pub fn get_valid_tokens() -> SlackResult<SlackTokens> {
    let manager = TokenManager::new();

    match manager.load()? {
        Some(tokens) if tokens.has_bot_token() && !tokens.is_expired() => Ok(tokens),
        Some(tokens) if tokens.is_expired() => Err(SlackError::TokenExpired),
        Some(_) => Err(SlackError::NoTokens),
        None => Err(SlackError::NoTokens),
    }
}

/// Check if valid Slack auth exists.
pub fn has_valid_slack_auth() -> bool {
    get_valid_tokens().is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tokens_new() {
        let tokens = SlackTokens::new("xoxb-test");
        assert!(tokens.has_bot_token());
        assert_eq!(tokens.bot_token(), Some("xoxb-test"));
    }

    #[test]
    fn test_tokens_builder_pattern() {
        let tokens = SlackTokens::empty()
            .with_bot_token("xoxb-test")
            .with_app_token("xapp-test")
            .with_team_id("T123")
            .with_expires_at(chrono::Utc::now().timestamp() + 3600);

        assert!(tokens.has_bot_token());
        assert!(!tokens.is_expired());
        assert_eq!(tokens.team_id, Some("T123".to_string()));
    }

    #[test]
    fn test_token_expiration() {
        let now = chrono::Utc::now().timestamp();

        // Not expired
        let tokens = SlackTokens::empty().with_expires_at(now + 3600);
        assert!(!tokens.is_expired());

        // Expired
        let tokens = SlackTokens::empty().with_expires_at(now - 100);
        assert!(tokens.is_expired());

        // Expires soon
        let tokens = SlackTokens::empty().with_expires_at(now + 30);
        assert!(tokens.expires_soon(60));
        assert!(!tokens.expires_soon(10));
    }

    #[test]
    fn test_metadata_no_secrets() {
        let tokens = SlackTokens::empty()
            .with_bot_token("secret-token")
            .with_team_id("T123");

        let metadata = tokens.to_metadata();
        assert!(metadata.has_bot_token);
        assert_eq!(metadata.team_id, Some("T123".to_string()));

        // Metadata serialization should not contain the actual token
        let json = serde_json::to_string(&metadata).unwrap();
        assert!(!json.contains("secret-token"));
    }
}
