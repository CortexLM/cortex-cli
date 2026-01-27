//! Configuration for Slack integration.
//!
//! Supports loading from environment variables and config files.
//! Follows Slack app security best practices.

use crate::error::{SlackError, SlackResult};
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};

/// Default OAuth scopes required for the Cortex Slack bot.
pub const DEFAULT_BOT_SCOPES: &[&str] = &[
    "app_mentions:read", // Read @mentions
    "channels:history",  // Read public channel messages
    "chat:write",        // Send messages
    "commands",          // Slash commands
    "im:history",        // Read DM history
    "im:write",          // Send DMs
    "users:read",        // Read user info
    "channels:read",     // Read channel info
    "groups:read",       // Read private channel info
    "mpim:read",         // Read multi-party IM info
];

/// Slack API base URL.
pub const SLACK_API_BASE: &str = "https://slack.com/api";

/// Slack OAuth authorization URL.
pub const SLACK_OAUTH_AUTHORIZE_URL: &str = "https://slack.com/oauth/v2/authorize";

/// Slack OAuth token URL.
pub const SLACK_OAUTH_TOKEN_URL: &str = "https://slack.com/api/oauth.v2.access";

/// Timestamp tolerance for signature validation (5 minutes in seconds).
pub const SIGNATURE_TIMESTAMP_TOLERANCE: i64 = 300;

/// Keyring service name for Slack credentials.
pub const SLACK_KEYRING_SERVICE: &str = "cortex-slack";

/// Keyring keys for different credential types.
pub const KEYRING_KEY_BOT_TOKEN: &str = "bot_token";
pub const KEYRING_KEY_APP_TOKEN: &str = "app_token";
pub const KEYRING_KEY_REFRESH_TOKEN: &str = "refresh_token";
pub const KEYRING_KEY_METADATA: &str = "slack_metadata";

/// Slack integration configuration.
///
/// Sensitive values (tokens, secrets) are wrapped in SecretString
/// to prevent accidental logging.
#[derive(Debug, Clone)]
pub struct SlackConfig {
    /// Bot OAuth token (xoxb-...).
    bot_token: Option<SecretString>,
    /// App-level token for Socket Mode (xapp-...).
    app_token: Option<SecretString>,
    /// Signing secret for request verification.
    signing_secret: Option<SecretString>,
    /// Client ID for OAuth flow.
    pub client_id: Option<String>,
    /// Client secret for OAuth flow (sensitive).
    client_secret: Option<SecretString>,
    /// Team ID (workspace).
    pub team_id: Option<String>,
    /// Bot user ID.
    pub bot_user_id: Option<String>,
    /// Whether Socket Mode is enabled.
    pub socket_mode_enabled: bool,
    /// Token expiration timestamp.
    pub token_expires_at: Option<i64>,
}

impl SlackConfig {
    /// Create a new empty configuration.
    pub fn new() -> Self {
        Self {
            bot_token: None,
            app_token: None,
            signing_secret: None,
            client_id: None,
            client_secret: None,
            team_id: None,
            bot_user_id: None,
            socket_mode_enabled: false,
            token_expires_at: None,
        }
    }

    /// Load configuration from environment variables.
    ///
    /// Environment variables:
    /// - `SLACK_BOT_TOKEN` - Bot OAuth token
    /// - `SLACK_APP_TOKEN` - App-level token for Socket Mode
    /// - `SLACK_SIGNING_SECRET` - Signing secret for verification
    /// - `SLACK_CLIENT_ID` - OAuth client ID
    /// - `SLACK_CLIENT_SECRET` - OAuth client secret
    pub fn from_env() -> SlackResult<Self> {
        Ok(Self {
            bot_token: std::env::var("SLACK_BOT_TOKEN")
                .ok()
                .filter(|s| !s.is_empty())
                .map(SecretString::from),
            app_token: std::env::var("SLACK_APP_TOKEN")
                .ok()
                .filter(|s| !s.is_empty())
                .map(SecretString::from),
            signing_secret: std::env::var("SLACK_SIGNING_SECRET")
                .ok()
                .filter(|s| !s.is_empty())
                .map(SecretString::from),
            client_id: std::env::var("SLACK_CLIENT_ID")
                .ok()
                .filter(|s| !s.is_empty()),
            client_secret: std::env::var("SLACK_CLIENT_SECRET")
                .ok()
                .filter(|s| !s.is_empty())
                .map(SecretString::from),
            team_id: std::env::var("SLACK_TEAM_ID")
                .ok()
                .filter(|s| !s.is_empty()),
            bot_user_id: std::env::var("SLACK_BOT_USER_ID")
                .ok()
                .filter(|s| !s.is_empty()),
            socket_mode_enabled: std::env::var("SLACK_SOCKET_MODE")
                .ok()
                .map(|v| v == "1" || v.to_lowercase() == "true")
                .unwrap_or(false),
            token_expires_at: None,
        })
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

    /// Set the signing secret.
    pub fn with_signing_secret(mut self, secret: impl Into<String>) -> Self {
        self.signing_secret = Some(SecretString::from(secret.into()));
        self
    }

    /// Set the client ID.
    pub fn with_client_id(mut self, id: impl Into<String>) -> Self {
        self.client_id = Some(id.into());
        self
    }

    /// Set the client secret.
    pub fn with_client_secret(mut self, secret: impl Into<String>) -> Self {
        self.client_secret = Some(SecretString::from(secret.into()));
        self
    }

    /// Set the team ID.
    pub fn with_team_id(mut self, id: impl Into<String>) -> Self {
        self.team_id = Some(id.into());
        self
    }

    /// Set the bot user ID.
    pub fn with_bot_user_id(mut self, id: impl Into<String>) -> Self {
        self.bot_user_id = Some(id.into());
        self
    }

    /// Enable Socket Mode.
    pub fn with_socket_mode(mut self, enabled: bool) -> Self {
        self.socket_mode_enabled = enabled;
        self
    }

    /// Set token expiration.
    pub fn with_token_expires_at(mut self, timestamp: i64) -> Self {
        self.token_expires_at = Some(timestamp);
        self
    }

    /// Get the bot token (exposes the secret - use carefully).
    pub fn bot_token(&self) -> Option<&str> {
        self.bot_token.as_ref().map(|s| s.expose_secret().as_ref())
    }

    /// Get the app token (exposes the secret - use carefully).
    pub fn app_token(&self) -> Option<&str> {
        self.app_token.as_ref().map(|s| s.expose_secret().as_ref())
    }

    /// Get the signing secret (exposes the secret - use carefully).
    pub fn signing_secret(&self) -> Option<&str> {
        self.signing_secret
            .as_ref()
            .map(|s| s.expose_secret().as_ref())
    }

    /// Get the client secret (exposes the secret - use carefully).
    pub fn client_secret(&self) -> Option<&str> {
        self.client_secret
            .as_ref()
            .map(|s| s.expose_secret().as_ref())
    }

    /// Check if bot token is available.
    pub fn has_bot_token(&self) -> bool {
        self.bot_token.is_some()
    }

    /// Check if app token is available (for Socket Mode).
    pub fn has_app_token(&self) -> bool {
        self.app_token.is_some()
    }

    /// Check if signing secret is available.
    pub fn has_signing_secret(&self) -> bool {
        self.signing_secret.is_some()
    }

    /// Check if OAuth credentials are configured.
    pub fn has_oauth_credentials(&self) -> bool {
        self.client_id.is_some() && self.client_secret.is_some()
    }

    /// Check if the token is expired.
    pub fn is_token_expired(&self) -> bool {
        match self.token_expires_at {
            Some(expires_at) => {
                let now = chrono::Utc::now().timestamp();
                now >= expires_at
            }
            None => false,
        }
    }

    /// Check if the token expires soon (within threshold seconds).
    pub fn token_expires_soon(&self, threshold_secs: i64) -> bool {
        match self.token_expires_at {
            Some(expires_at) => {
                let now = chrono::Utc::now().timestamp();
                expires_at - now < threshold_secs
            }
            None => false,
        }
    }

    /// Validate that required configuration is present for bot operation.
    pub fn validate_for_bot(&self) -> SlackResult<()> {
        if self.bot_token.is_none() {
            return Err(SlackError::ConfigMissing(
                "Bot token is required. Set SLACK_BOT_TOKEN or run 'cortex slack login'."
                    .to_string(),
            ));
        }
        Ok(())
    }

    /// Validate that required configuration is present for OAuth flow.
    pub fn validate_for_oauth(&self) -> SlackResult<()> {
        if self.client_id.is_none() {
            return Err(SlackError::ConfigMissing(
                "Client ID is required for OAuth. Set SLACK_CLIENT_ID.".to_string(),
            ));
        }
        if self.client_secret.is_none() {
            return Err(SlackError::ConfigMissing(
                "Client secret is required for OAuth. Set SLACK_CLIENT_SECRET.".to_string(),
            ));
        }
        Ok(())
    }

    /// Convert to serializable metadata (without secrets).
    pub fn to_metadata(&self) -> SlackConfigMetadata {
        SlackConfigMetadata {
            has_bot_token: self.bot_token.is_some(),
            has_app_token: self.app_token.is_some(),
            has_signing_secret: self.signing_secret.is_some(),
            client_id: self.client_id.clone(),
            team_id: self.team_id.clone(),
            bot_user_id: self.bot_user_id.clone(),
            socket_mode_enabled: self.socket_mode_enabled,
            token_expires_at: self.token_expires_at,
        }
    }
}

impl Default for SlackConfig {
    fn default() -> Self {
        Self::new()
    }
}

/// Serializable metadata for config (no secrets).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlackConfigMetadata {
    pub has_bot_token: bool,
    pub has_app_token: bool,
    pub has_signing_secret: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub team_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bot_user_id: Option<String>,
    pub socket_mode_enabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token_expires_at: Option<i64>,
}

/// Builder for SlackConfig.
#[derive(Debug, Default)]
pub struct SlackConfigBuilder {
    config: SlackConfig,
}

impl SlackConfigBuilder {
    /// Create a new builder.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set bot token.
    pub fn bot_token(mut self, token: impl Into<String>) -> Self {
        self.config = self.config.with_bot_token(token);
        self
    }

    /// Set app token.
    pub fn app_token(mut self, token: impl Into<String>) -> Self {
        self.config = self.config.with_app_token(token);
        self
    }

    /// Set signing secret.
    pub fn signing_secret(mut self, secret: impl Into<String>) -> Self {
        self.config = self.config.with_signing_secret(secret);
        self
    }

    /// Set client ID.
    pub fn client_id(mut self, id: impl Into<String>) -> Self {
        self.config = self.config.with_client_id(id);
        self
    }

    /// Set client secret.
    pub fn client_secret(mut self, secret: impl Into<String>) -> Self {
        self.config = self.config.with_client_secret(secret);
        self
    }

    /// Set team ID.
    pub fn team_id(mut self, id: impl Into<String>) -> Self {
        self.config = self.config.with_team_id(id);
        self
    }

    /// Enable Socket Mode.
    pub fn socket_mode(mut self, enabled: bool) -> Self {
        self.config = self.config.with_socket_mode(enabled);
        self
    }

    /// Build the config.
    pub fn build(self) -> SlackConfig {
        self.config
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_new() {
        let config = SlackConfig::new();
        assert!(!config.has_bot_token());
        assert!(!config.has_app_token());
    }

    #[test]
    fn test_config_builder() {
        let config = SlackConfigBuilder::new()
            .bot_token("xoxb-test")
            .client_id("client123")
            .build();

        assert!(config.has_bot_token());
        assert_eq!(config.bot_token(), Some("xoxb-test"));
        assert_eq!(config.client_id, Some("client123".to_string()));
    }

    #[test]
    fn test_token_expiration() {
        let now = chrono::Utc::now().timestamp();

        // Not expired
        let config = SlackConfig::new().with_token_expires_at(now + 3600);
        assert!(!config.is_token_expired());

        // Expired
        let config = SlackConfig::new().with_token_expires_at(now - 100);
        assert!(config.is_token_expired());

        // Expires soon
        let config = SlackConfig::new().with_token_expires_at(now + 30);
        assert!(config.token_expires_soon(60));
        assert!(!config.token_expires_soon(10));
    }

    #[test]
    fn test_metadata() {
        let config = SlackConfigBuilder::new()
            .bot_token("secret")
            .team_id("T123")
            .build();

        let metadata = config.to_metadata();
        assert!(metadata.has_bot_token);
        assert_eq!(metadata.team_id, Some("T123".to_string()));
    }
}
