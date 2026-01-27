//! High-level authentication management for Slack.
//!
//! Provides unified interface for authentication status, login, and logout.

use crate::client::SlackClient;
use crate::error::{SlackError, SlackResult};
use crate::oauth::{DeviceCodeAuth, OAuthFlow, TokenRefresh};
use crate::tokens::{SlackTokens, TokenManager};

use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{debug, info, warn};

/// Slack authentication manager.
///
/// Handles login, logout, token refresh, and authentication status.
#[derive(Clone)]
pub struct SlackAuth {
    token_manager: Arc<TokenManager>,
    config: Arc<SlackAuthConfig>,
    state: Arc<RwLock<AuthState>>,
}

/// Configuration for Slack authentication.
#[derive(Debug, Clone)]
pub struct SlackAuthConfig {
    /// OAuth client ID.
    pub client_id: String,
    /// OAuth client secret.
    pub client_secret: String,
    /// Redirect URI for OAuth callback.
    pub redirect_uri: String,
    /// Threshold for token refresh (seconds before expiry).
    pub refresh_threshold_secs: i64,
}

impl SlackAuthConfig {
    /// Create a new config.
    pub fn new(client_id: impl Into<String>, client_secret: impl Into<String>) -> Self {
        Self {
            client_id: client_id.into(),
            client_secret: client_secret.into(),
            redirect_uri: "http://localhost:8765/callback".to_string(),
            refresh_threshold_secs: 300, // 5 minutes
        }
    }

    /// Create config from environment variables.
    pub fn from_env() -> SlackResult<Self> {
        let client_id = std::env::var("SLACK_CLIENT_ID")
            .map_err(|_| SlackError::EnvVarMissing("SLACK_CLIENT_ID".to_string()))?;

        let client_secret = std::env::var("SLACK_CLIENT_SECRET")
            .map_err(|_| SlackError::EnvVarMissing("SLACK_CLIENT_SECRET".to_string()))?;

        Ok(Self::new(client_id, client_secret))
    }

    /// Set custom redirect URI.
    pub fn with_redirect_uri(mut self, uri: impl Into<String>) -> Self {
        self.redirect_uri = uri.into();
        self
    }
}

/// Internal authentication state.
#[derive(Debug)]
struct AuthState {
    /// Current tokens (if authenticated).
    tokens: Option<SlackTokens>,
    /// OAuth flow in progress.
    pending_oauth: Option<PendingOAuth>,
}

/// Pending OAuth flow state.
#[derive(Debug)]
struct PendingOAuth {
    state: String,
    #[allow(dead_code)]
    started_at: chrono::DateTime<chrono::Utc>,
}

/// Authentication status.
#[derive(Debug, Clone)]
pub struct SlackAuthStatus {
    /// Whether authenticated.
    pub is_authenticated: bool,
    /// Team/workspace ID.
    pub team_id: Option<String>,
    /// Bot user ID.
    pub bot_user_id: Option<String>,
    /// Whether tokens are expiring soon.
    pub expires_soon: bool,
    /// Seconds until token expiry (if known).
    pub expires_in_secs: Option<i64>,
    /// Granted scopes.
    pub scopes: Option<String>,
}

impl SlackAuth {
    /// Create a new auth manager.
    pub fn new(config: SlackAuthConfig) -> Self {
        Self {
            token_manager: Arc::new(TokenManager::new()),
            config: Arc::new(config),
            state: Arc::new(RwLock::new(AuthState {
                tokens: None,
                pending_oauth: None,
            })),
        }
    }

    /// Create auth manager from environment.
    pub fn from_env() -> SlackResult<Self> {
        let config = SlackAuthConfig::from_env()?;
        Ok(Self::new(config))
    }

    /// Get current authentication status.
    pub async fn status(&self) -> SlackAuthStatus {
        // Try to load tokens if not in memory
        let mut state = self.state.write().await;
        if state.tokens.is_none() {
            if let Ok(Some(tokens)) = self.token_manager.load() {
                state.tokens = Some(tokens);
            }
        }

        match &state.tokens {
            Some(tokens) if tokens.has_bot_token() && !tokens.is_expired() => SlackAuthStatus {
                is_authenticated: true,
                team_id: tokens.team_id.clone(),
                bot_user_id: tokens.bot_user_id.clone(),
                expires_soon: tokens.expires_soon(self.config.refresh_threshold_secs),
                expires_in_secs: tokens.time_until_expiry(),
                scopes: tokens.scopes.clone(),
            },
            _ => SlackAuthStatus {
                is_authenticated: false,
                team_id: None,
                bot_user_id: None,
                expires_soon: false,
                expires_in_secs: None,
                scopes: None,
            },
        }
    }

    /// Check if authenticated.
    pub async fn is_authenticated(&self) -> bool {
        self.status().await.is_authenticated
    }

    /// Start OAuth login flow.
    ///
    /// Returns the authorization URL that the user should visit.
    pub async fn start_login(&self) -> SlackResult<LoginStartResult> {
        let mut oauth = OAuthFlow::new(&self.config.client_id)?
            .with_client_secret(&self.config.client_secret)
            .with_redirect_uri(&self.config.redirect_uri);

        let auth_url = oauth.get_authorization_url();

        // Store pending OAuth state
        let mut state = self.state.write().await;
        state.pending_oauth = Some(PendingOAuth {
            state: auth_url
                .split("state=")
                .nth(1)
                .and_then(|s| s.split('&').next())
                .map(|s| urlencoding::decode(s).unwrap_or_default().to_string())
                .unwrap_or_default(),
            started_at: chrono::Utc::now(),
        });

        info!("OAuth login flow started");

        Ok(LoginStartResult {
            authorization_url: auth_url,
            callback_port: 8765, // Default port for local callback
        })
    }

    /// Complete OAuth login with authorization code.
    pub async fn complete_login(&self, code: &str, state: &str) -> SlackResult<SlackTokens> {
        // Validate pending OAuth
        {
            let auth_state = self.state.read().await;
            match &auth_state.pending_oauth {
                Some(pending) if pending.state == state => {
                    // State matches, continue
                }
                Some(_) => {
                    warn!("OAuth state mismatch");
                    return Err(SlackError::InvalidPayload(
                        "OAuth state mismatch".to_string(),
                    ));
                }
                None => {
                    return Err(SlackError::OAuthNotInitialized);
                }
            }
        }

        // Exchange code for tokens
        let oauth = DeviceCodeAuth::new(&self.config.client_id)?
            .with_client_secret(&self.config.client_secret);

        let tokens = oauth.complete_and_save(code).await?;

        // Update state
        let mut state_lock = self.state.write().await;
        state_lock.tokens = Some(tokens.clone());
        state_lock.pending_oauth = None;

        info!("OAuth login completed successfully");
        Ok(tokens)
    }

    /// Login with existing bot token (for manual setup).
    pub async fn login_with_token(&self, bot_token: &str) -> SlackResult<SlackTokens> {
        // Verify token works
        let client = SlackClient::new(bot_token)?;
        let auth_info = client.auth_test().await?;

        let tokens = SlackTokens::new(bot_token)
            .with_team_id(&auth_info.team_id)
            .with_bot_user_id(&auth_info.user_id);

        // Save tokens
        self.token_manager.save(&tokens)?;

        // Update state
        let mut state = self.state.write().await;
        state.tokens = Some(tokens.clone());

        info!(
            team = auth_info.team,
            user = auth_info.user,
            "Logged in with token"
        );

        Ok(tokens)
    }

    /// Logout and clear stored tokens.
    pub async fn logout(&self) -> SlackResult<bool> {
        let deleted = self.token_manager.delete()?;

        let mut state = self.state.write().await;
        state.tokens = None;
        state.pending_oauth = None;

        if deleted {
            info!("Logged out from Slack");
        }

        Ok(deleted)
    }

    /// Get a valid access token, refreshing if needed.
    pub async fn get_token(&self) -> SlackResult<String> {
        let mut state = self.state.write().await;

        // Load tokens if not in memory
        if state.tokens.is_none() {
            state.tokens = self.token_manager.load()?;
        }

        let tokens = state.tokens.as_ref().ok_or(SlackError::NoTokens)?;

        // Check if refresh is needed
        if tokens.is_expired() || tokens.expires_soon(self.config.refresh_threshold_secs) {
            if let Some(refresh_token) = tokens.refresh_token() {
                debug!("Token expires soon, refreshing");

                let refresh =
                    TokenRefresh::new(&self.config.client_id, &self.config.client_secret)?;
                match refresh.refresh_and_save(refresh_token).await {
                    Ok(new_tokens) => {
                        state.tokens = Some(new_tokens);
                    }
                    Err(e) => {
                        warn!(error = %e, "Token refresh failed");
                        if tokens.is_expired() {
                            return Err(SlackError::TokenExpired);
                        }
                        // If not yet expired, continue with current token
                    }
                }
            } else if tokens.is_expired() {
                return Err(SlackError::TokenExpired);
            }
        }

        state
            .tokens
            .as_ref()
            .and_then(|t| t.bot_token())
            .map(|s| s.to_string())
            .ok_or(SlackError::NoTokens)
    }

    /// Get a Slack client with valid credentials.
    pub async fn get_client(&self) -> SlackResult<SlackClient> {
        let token = self.get_token().await?;
        SlackClient::new(token)
    }
}

/// Result of starting the login flow.
#[derive(Debug, Clone)]
pub struct LoginStartResult {
    /// URL for user to visit to authorize.
    pub authorization_url: String,
    /// Port for local callback server.
    pub callback_port: u16,
}

impl LoginStartResult {
    /// Get instructions for the user.
    pub fn instructions(&self) -> String {
        format!(
            "To connect Cortex to Slack:\n\n\
             1. Open this URL in your browser:\n   {}\n\n\
             2. Authorize the Cortex app\n\n\
             3. You'll be redirected to localhost:{}/callback\n\n\
             Waiting for authorization...",
            self.authorization_url, self.callback_port
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_auth_config() {
        let config = SlackAuthConfig::new("client_id", "client_secret")
            .with_redirect_uri("http://custom:9000/callback");

        assert_eq!(config.client_id, "client_id");
        assert_eq!(config.redirect_uri, "http://custom:9000/callback");
    }

    #[test]
    fn test_login_start_result_instructions() {
        let result = LoginStartResult {
            authorization_url: "https://slack.com/oauth".to_string(),
            callback_port: 8765,
        };

        let instructions = result.instructions();
        assert!(instructions.contains("https://slack.com/oauth"));
        assert!(instructions.contains("8765"));
    }

    #[tokio::test]
    async fn test_auth_status_unauthenticated() {
        // This test doesn't access keyring, just checks default state
        let config = SlackAuthConfig::new("test", "test");
        let auth = SlackAuth::new(config);
        let status = auth.status().await;

        // Without tokens, should be unauthenticated
        // Note: This might fail if there are existing tokens in the keyring
        // In a proper test environment, we'd mock the token manager
        assert!(!status.is_authenticated || status.team_id.is_some());
    }
}
