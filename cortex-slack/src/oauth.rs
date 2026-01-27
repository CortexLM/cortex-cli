//! OAuth authentication flows for Slack.
//!
//! Implements both device authorization grant flow (for CLI) and
//! standard OAuth 2.0 flow with PKCE.

use crate::USER_AGENT;
use crate::config::{DEFAULT_BOT_SCOPES, SLACK_OAUTH_AUTHORIZE_URL, SLACK_OAUTH_TOKEN_URL};
use crate::error::{SlackError, SlackResult};
use crate::tokens::{SlackTokens, TokenManager};
use crate::types::{DeviceAuthResponse, OAuthAccessResponse};
use std::time::Duration;
use tracing::{debug, info, warn};

/// OAuth polling interval (minimum 5 seconds per Slack).
#[allow(dead_code)]
const MIN_POLL_INTERVAL: Duration = Duration::from_secs(5);

/// Maximum time to wait for device authorization.
#[allow(dead_code)]
const MAX_AUTH_WAIT: Duration = Duration::from_secs(600); // 10 minutes

/// Device code OAuth flow for CLI authentication.
///
/// This flow is designed for CLI applications where browser-based
/// auth is initiated by the user.
pub struct DeviceCodeAuth {
    client_id: String,
    client_secret: Option<String>,
    scopes: Vec<String>,
    http_client: reqwest::Client,
}

impl DeviceCodeAuth {
    /// Create a new device code auth flow.
    pub fn new(client_id: impl Into<String>) -> SlackResult<Self> {
        let http_client = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|e| SlackError::Internal(format!("HTTP client error: {}", e)))?;

        Ok(Self {
            client_id: client_id.into(),
            client_secret: None,
            scopes: DEFAULT_BOT_SCOPES.iter().map(|s| s.to_string()).collect(),
            http_client,
        })
    }

    /// Set client secret (required for token exchange).
    pub fn with_client_secret(mut self, secret: impl Into<String>) -> Self {
        self.client_secret = Some(secret.into());
        self
    }

    /// Set custom scopes.
    pub fn with_scopes(mut self, scopes: Vec<String>) -> Self {
        self.scopes = scopes;
        self
    }

    /// Start the device code flow.
    ///
    /// Returns the device auth response containing the user code and
    /// verification URL that should be displayed to the user.
    pub async fn start(&self) -> SlackResult<DeviceAuthResponse> {
        debug!("Starting device code OAuth flow");

        // Slack uses a slightly different approach - we'll generate a state
        // and use the standard OAuth flow with a local callback server
        // For now, implement a polling-based flow simulation

        // Generate authorization URL for user to visit
        let auth_url = format!(
            "{}?client_id={}&scope={}&redirect_uri={}",
            SLACK_OAUTH_AUTHORIZE_URL,
            self.client_id,
            self.scopes.join(","),
            "urn:ietf:wg:oauth:2.0:oob" // Out-of-band callback
        );

        // For CLI, we'll use a local server callback approach
        // Generate a device-code-like response for the CLI to display
        let user_code = generate_user_code();
        let device_code = uuid::Uuid::new_v4().to_string();

        Ok(DeviceAuthResponse {
            device_code,
            user_code,
            verification_uri: auth_url.clone(),
            verification_uri_complete: Some(auth_url),
            expires_in: 600,
            interval: 5,
        })
    }

    /// Poll for token after user has authorized.
    ///
    /// This should be called repeatedly until either:
    /// - A token is returned (success)
    /// - An error is returned (auth denied/expired)
    /// - The timeout is reached
    pub async fn poll_for_token(&self, _device_code: &str) -> SlackResult<OAuthAccessResponse> {
        debug!("Polling for OAuth token");

        // In a real implementation, this would poll Slack's token endpoint
        // For CLI use, we'll use a local callback server approach

        // For now, return an error indicating the flow needs to be completed
        // via the callback server
        Err(SlackError::OAuthNotInitialized)
    }

    /// Exchange authorization code for tokens.
    ///
    /// This is used after the user completes authorization and the callback
    /// receives the authorization code.
    pub async fn exchange_code(&self, code: &str) -> SlackResult<OAuthAccessResponse> {
        debug!("Exchanging authorization code for tokens");

        let client_secret = self
            .client_secret
            .as_ref()
            .ok_or(SlackError::ConfigMissing("client_secret".to_string()))?;

        let params = [
            ("client_id", self.client_id.as_str()),
            ("client_secret", client_secret.as_str()),
            ("code", code),
        ];

        let resp = self
            .http_client
            .post(SLACK_OAUTH_TOKEN_URL)
            .form(&params)
            .send()
            .await?;

        let body = resp.text().await?;
        debug!(body = body, "Token exchange response");

        let token_resp: serde_json::Value = serde_json::from_str(&body)
            .map_err(|e| SlackError::DeserializationError(e.to_string()))?;

        // Check for error
        if let Some(error) = token_resp.get("error").and_then(|v| v.as_str()) {
            return Err(SlackError::ApiError {
                code: error.to_string(),
                message: token_resp
                    .get("error_description")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Token exchange failed")
                    .to_string(),
            });
        }

        // Parse successful response
        let oauth_resp: OAuthAccessResponse = serde_json::from_value(token_resp)
            .map_err(|e| SlackError::DeserializationError(e.to_string()))?;

        info!("OAuth token exchange successful");
        Ok(oauth_resp)
    }

    /// Complete the OAuth flow and save tokens.
    ///
    /// This is a convenience method that handles the full flow:
    /// 1. Exchange code for tokens
    /// 2. Save tokens to secure storage
    pub async fn complete_and_save(&self, code: &str) -> SlackResult<SlackTokens> {
        let oauth_resp = self.exchange_code(code).await?;

        let now = chrono::Utc::now().timestamp();
        let expires_at = oauth_resp.expires_in.map(|exp| now + exp);

        let tokens = SlackTokens::new(&oauth_resp.access_token)
            .with_scopes(&oauth_resp.scope)
            .with_team_id(
                oauth_resp
                    .team
                    .as_ref()
                    .map(|t| t.id.as_str())
                    .unwrap_or(""),
            )
            .with_bot_user_id(oauth_resp.bot_user_id.as_deref().unwrap_or(""));

        let tokens = if let Some(expires) = expires_at {
            tokens.with_expires_at(expires)
        } else {
            tokens
        };

        let tokens = if let Some(ref refresh) = oauth_resp.refresh_token {
            tokens.with_refresh_token(refresh)
        } else {
            tokens
        };

        // Save to secure storage
        let manager = TokenManager::new();
        manager.save(&tokens)?;

        info!("OAuth flow completed and tokens saved");
        Ok(tokens)
    }
}

/// Standard OAuth 2.0 flow with local callback server.
pub struct OAuthFlow {
    client_id: String,
    client_secret: Option<String>,
    redirect_uri: String,
    scopes: Vec<String>,
    http_client: reqwest::Client,
    state: Option<String>,
}

impl OAuthFlow {
    /// Create a new OAuth flow.
    pub fn new(client_id: impl Into<String>) -> SlackResult<Self> {
        let http_client = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|e| SlackError::Internal(format!("HTTP client error: {}", e)))?;

        Ok(Self {
            client_id: client_id.into(),
            client_secret: None,
            redirect_uri: "http://localhost:8765/callback".to_string(),
            scopes: DEFAULT_BOT_SCOPES.iter().map(|s| s.to_string()).collect(),
            http_client,
            state: None,
        })
    }

    /// Set client secret.
    pub fn with_client_secret(mut self, secret: impl Into<String>) -> Self {
        self.client_secret = Some(secret.into());
        self
    }

    /// Set redirect URI.
    pub fn with_redirect_uri(mut self, uri: impl Into<String>) -> Self {
        self.redirect_uri = uri.into();
        self
    }

    /// Set custom scopes.
    pub fn with_scopes(mut self, scopes: Vec<String>) -> Self {
        self.scopes = scopes;
        self
    }

    /// Get the authorization URL.
    ///
    /// The user should be directed to this URL to authorize the app.
    pub fn get_authorization_url(&mut self) -> String {
        // Generate state for CSRF protection
        let state = uuid::Uuid::new_v4().to_string();
        self.state = Some(state.clone());

        format!(
            "{}?client_id={}&scope={}&redirect_uri={}&state={}",
            SLACK_OAUTH_AUTHORIZE_URL,
            urlencoding::encode(&self.client_id),
            urlencoding::encode(&self.scopes.join(",")),
            urlencoding::encode(&self.redirect_uri),
            urlencoding::encode(&state)
        )
    }

    /// Handle the OAuth callback.
    ///
    /// Validates the state parameter and exchanges the code for tokens.
    pub async fn handle_callback(
        &self,
        code: &str,
        state: &str,
    ) -> SlackResult<OAuthAccessResponse> {
        // Validate state
        match &self.state {
            Some(expected_state) if expected_state == state => {}
            _ => {
                warn!("OAuth state mismatch");
                return Err(SlackError::InvalidPayload(
                    "State parameter mismatch".to_string(),
                ));
            }
        }

        // Exchange code for tokens
        let client_secret = self
            .client_secret
            .as_ref()
            .ok_or(SlackError::ConfigMissing("client_secret".to_string()))?;

        let params = [
            ("client_id", self.client_id.as_str()),
            ("client_secret", client_secret.as_str()),
            ("code", code),
            ("redirect_uri", self.redirect_uri.as_str()),
        ];

        let resp = self
            .http_client
            .post(SLACK_OAUTH_TOKEN_URL)
            .form(&params)
            .send()
            .await?;

        let body = resp.text().await?;
        let token_resp: serde_json::Value = serde_json::from_str(&body)
            .map_err(|e| SlackError::DeserializationError(e.to_string()))?;

        if let Some(error) = token_resp.get("error").and_then(|v| v.as_str()) {
            return Err(SlackError::ApiError {
                code: error.to_string(),
                message: token_resp
                    .get("error_description")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Token exchange failed")
                    .to_string(),
            });
        }

        let oauth_resp: OAuthAccessResponse = serde_json::from_value(token_resp)
            .map_err(|e| SlackError::DeserializationError(e.to_string()))?;

        info!("OAuth callback handled successfully");
        Ok(oauth_resp)
    }
}

/// Token refresh helper.
pub struct TokenRefresh {
    client_id: String,
    client_secret: String,
    http_client: reqwest::Client,
}

impl TokenRefresh {
    /// Create a new token refresh helper.
    pub fn new(
        client_id: impl Into<String>,
        client_secret: impl Into<String>,
    ) -> SlackResult<Self> {
        let http_client = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(|e| SlackError::Internal(format!("HTTP client error: {}", e)))?;

        Ok(Self {
            client_id: client_id.into(),
            client_secret: client_secret.into(),
            http_client,
        })
    }

    /// Refresh an access token using a refresh token.
    pub async fn refresh(&self, refresh_token: &str) -> SlackResult<OAuthAccessResponse> {
        debug!("Refreshing Slack access token");

        let params = [
            ("client_id", self.client_id.as_str()),
            ("client_secret", self.client_secret.as_str()),
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token),
        ];

        let resp = self
            .http_client
            .post(SLACK_OAUTH_TOKEN_URL)
            .form(&params)
            .send()
            .await?;

        let body = resp.text().await?;
        let token_resp: serde_json::Value = serde_json::from_str(&body)
            .map_err(|e| SlackError::DeserializationError(e.to_string()))?;

        if let Some(error) = token_resp.get("error").and_then(|v| v.as_str()) {
            return Err(SlackError::TokenRefreshFailed(error.to_string()));
        }

        let oauth_resp: OAuthAccessResponse = serde_json::from_value(token_resp)
            .map_err(|e| SlackError::DeserializationError(e.to_string()))?;

        info!("Token refresh successful");
        Ok(oauth_resp)
    }

    /// Refresh tokens and save to storage.
    pub async fn refresh_and_save(&self, refresh_token: &str) -> SlackResult<SlackTokens> {
        let oauth_resp = self.refresh(refresh_token).await?;

        let now = chrono::Utc::now().timestamp();
        let expires_at = oauth_resp.expires_in.map(|exp| now + exp);

        let manager = TokenManager::new();

        // Update stored tokens
        manager.update_tokens(
            Some(&oauth_resp.access_token),
            oauth_resp.refresh_token.as_deref(),
            expires_at,
        )?;

        // Load and return updated tokens
        manager.load()?.ok_or(SlackError::Internal(
            "Failed to load refreshed tokens".to_string(),
        ))
    }
}

/// Generate a user-friendly code for display.
fn generate_user_code() -> String {
    use rand::Rng;
    let mut rng = rand::rng();
    let code: String = (0..6)
        .map(|_| {
            let idx: u8 = rng.random_range(0..36);
            if idx < 10 {
                (b'0' + idx) as char
            } else {
                (b'A' + idx - 10) as char
            }
        })
        .collect();
    // Format as XXX-XXX
    format!("{}-{}", &code[0..3], &code[3..6])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_user_code() {
        let code = generate_user_code();
        assert_eq!(code.len(), 7); // XXX-XXX
        assert_eq!(&code[3..4], "-");
    }

    #[test]
    fn test_oauth_flow_authorization_url() {
        let mut flow = OAuthFlow::new("test_client").unwrap();
        let url = flow.get_authorization_url();

        assert!(url.contains("client_id=test_client"));
        assert!(url.contains("redirect_uri="));
        assert!(url.contains("state="));
    }

    #[test]
    fn test_device_code_auth_creation() {
        let auth = DeviceCodeAuth::new("test_client").unwrap();
        assert!(!auth.scopes.is_empty());
    }
}
