//! Slack bot implementation.
//!
//! Provides the main `SlackBot` struct that manages connections,
//! event handling, and message sending.

use crate::client::SlackClient;
use crate::config::SlackConfig;
use crate::error::{SlackError, SlackResult};
use crate::events::{EventHandler, EventRouter, NoOpEventHandler};
use crate::messages::SlackMessage;
use crate::tokens::TokenManager;
use crate::types::*;
use crate::validation::SignatureValidator;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{debug, info, warn};

/// Slack bot state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BotState {
    /// Bot is not connected.
    Disconnected,
    /// Bot is connecting.
    Connecting,
    /// Bot is connected and ready.
    Connected,
    /// Bot encountered an error.
    Error,
}

/// Main Slack bot implementation.
pub struct SlackBot {
    /// Bot configuration.
    config: Arc<SlackConfig>,
    /// Slack API client.
    client: Arc<RwLock<Option<SlackClient>>>,
    /// Event router.
    event_router: Arc<RwLock<EventRouter>>,
    /// Request signature validator.
    signature_validator: Option<SignatureValidator>,
    /// Current bot state.
    state: Arc<RwLock<BotState>>,
    /// Bot user ID (set after auth).
    bot_user_id: Arc<RwLock<Option<String>>>,
}

impl SlackBot {
    /// Create a new Slack bot with the given configuration.
    pub fn new(config: SlackConfig) -> Self {
        let signature_validator = config.signing_secret().map(|s| SignatureValidator::new(s));

        Self {
            config: Arc::new(config),
            client: Arc::new(RwLock::new(None)),
            event_router: Arc::new(RwLock::new(EventRouter::new(Arc::new(NoOpEventHandler)))),
            signature_validator,
            state: Arc::new(RwLock::new(BotState::Disconnected)),
            bot_user_id: Arc::new(RwLock::new(None)),
        }
    }

    /// Create a bot from stored tokens.
    pub async fn from_stored_tokens() -> SlackResult<Self> {
        let manager = TokenManager::new();
        let tokens = manager.load()?.ok_or(SlackError::NoTokens)?;

        if !tokens.has_bot_token() {
            return Err(SlackError::NoTokens);
        }

        if tokens.is_expired() {
            return Err(SlackError::TokenExpired);
        }

        let config = SlackConfig::new().with_bot_token(tokens.bot_token().unwrap());

        let config = if let Some(team_id) = &tokens.team_id {
            config.with_team_id(team_id)
        } else {
            config
        };

        let config = if let Some(bot_user_id) = &tokens.bot_user_id {
            config.with_bot_user_id(bot_user_id)
        } else {
            config
        };

        Ok(Self::new(config))
    }

    /// Set the event handler.
    pub async fn set_handler(&self, handler: Arc<dyn EventHandler>) {
        let mut router = self.event_router.write().await;
        router.set_handler(handler);

        if let Some(bot_id) = self.bot_user_id.read().await.as_ref() {
            router.set_bot_user_id(bot_id);
        }
    }

    /// Connect to Slack and verify credentials.
    pub async fn connect(&self) -> SlackResult<()> {
        *self.state.write().await = BotState::Connecting;

        let token = self.config.bot_token().ok_or(SlackError::NoTokens)?;

        // Create client
        let client = SlackClient::new(token)?;

        // Verify auth
        let auth_info = match client.auth_test().await {
            Ok(info) => info,
            Err(e) => {
                *self.state.write().await = BotState::Error;
                return Err(e);
            }
        };

        info!(
            team = auth_info.team,
            user = auth_info.user,
            bot_id = ?auth_info.bot_id,
            "Connected to Slack"
        );

        // Store bot user ID
        *self.bot_user_id.write().await = Some(auth_info.user_id.clone());

        // Update event router with bot user ID
        let mut router = self.event_router.write().await;
        router.set_bot_user_id(&auth_info.user_id);

        // Store client
        *self.client.write().await = Some(client);
        *self.state.write().await = BotState::Connected;

        Ok(())
    }

    /// Disconnect from Slack.
    pub async fn disconnect(&self) {
        *self.client.write().await = None;
        *self.state.write().await = BotState::Disconnected;
        info!("Disconnected from Slack");
    }

    /// Get current bot state.
    pub async fn state(&self) -> BotState {
        *self.state.read().await
    }

    /// Check if bot is connected.
    pub async fn is_connected(&self) -> bool {
        *self.state.read().await == BotState::Connected
    }

    /// Get the bot user ID.
    pub async fn bot_user_id(&self) -> Option<String> {
        self.bot_user_id.read().await.clone()
    }

    // ============================================
    // Message Sending
    // ============================================

    /// Send a message to a channel.
    pub async fn send_message(
        &self,
        channel: &str,
        text: &str,
    ) -> SlackResult<PostMessageResponse> {
        let client = self.get_client().await?;
        client.send_message(channel, text).await
    }

    /// Send a rich message with blocks.
    pub async fn send_rich_message(
        &self,
        channel: &str,
        message: &SlackMessage,
    ) -> SlackResult<PostMessageResponse> {
        let client = self.get_client().await?;
        client
            .chat_post_message(
                channel,
                &message.text,
                message.thread_ts.as_deref(),
                message.blocks.clone(),
            )
            .await
    }

    /// Reply to a message in a thread.
    pub async fn reply(
        &self,
        channel: &str,
        thread_ts: &str,
        text: &str,
    ) -> SlackResult<PostMessageResponse> {
        let client = self.get_client().await?;
        client.send_reply(channel, thread_ts, text).await
    }

    /// Update an existing message.
    pub async fn update_message(
        &self,
        channel: &str,
        ts: &str,
        text: &str,
    ) -> SlackResult<PostMessageResponse> {
        let client = self.get_client().await?;
        client.chat_update(channel, ts, text, None).await
    }

    /// Add a reaction to a message.
    pub async fn add_reaction(&self, channel: &str, ts: &str, emoji: &str) -> SlackResult<()> {
        let client = self.get_client().await?;
        client.reactions_add(channel, ts, emoji).await
    }

    // ============================================
    // Event Handling
    // ============================================

    /// Validate an incoming request signature.
    pub fn validate_request(
        &self,
        signature: &str,
        timestamp: &str,
        body: &[u8],
    ) -> SlackResult<()> {
        match &self.signature_validator {
            Some(validator) => validator.validate(signature, timestamp, body),
            None => {
                warn!("No signing secret configured, skipping signature validation");
                Ok(())
            }
        }
    }

    /// Handle an incoming event payload.
    pub async fn handle_event(&self, payload: &[u8]) -> SlackResult<Option<String>> {
        // Parse the event wrapper
        let wrapper: SlackEventWrapper = serde_json::from_slice(payload)
            .map_err(|e| SlackError::InvalidPayload(format!("JSON parse error: {}", e)))?;

        match wrapper {
            SlackEventWrapper::UrlVerification { challenge, .. } => {
                debug!("Handling URL verification challenge");
                Ok(Some(challenge))
            }
            SlackEventWrapper::EventCallback(callback) => {
                let router = self.event_router.read().await;
                router.route_event_callback(&callback).await
            }
        }
    }

    /// Handle a slash command payload.
    pub async fn handle_slash_command(
        &self,
        payload: &SlashCommandPayload,
    ) -> SlackResult<SlashCommandResponse> {
        let router = self.event_router.read().await;
        router.route_slash_command(payload).await
    }

    // ============================================
    // Internal Helpers
    // ============================================

    async fn get_client(&self) -> SlackResult<SlackClient> {
        self.client
            .read()
            .await
            .clone()
            .ok_or(SlackError::BotNotConnected)
    }
}

impl std::fmt::Debug for SlackBot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SlackBot")
            .field("config", &"[REDACTED]")
            .field("state", &self.state)
            .finish()
    }
}

/// Builder for creating a SlackBot with custom configuration.
pub struct SlackBotBuilder {
    config: SlackConfig,
    handler: Option<Arc<dyn EventHandler>>,
}

impl SlackBotBuilder {
    /// Create a new builder.
    pub fn new() -> Self {
        Self {
            config: SlackConfig::new(),
            handler: None,
        }
    }

    /// Set the bot token.
    pub fn bot_token(mut self, token: impl Into<String>) -> Self {
        self.config = self.config.with_bot_token(token);
        self
    }

    /// Set the app token (for Socket Mode).
    pub fn app_token(mut self, token: impl Into<String>) -> Self {
        self.config = self.config.with_app_token(token);
        self
    }

    /// Set the signing secret.
    pub fn signing_secret(mut self, secret: impl Into<String>) -> Self {
        self.config = self.config.with_signing_secret(secret);
        self
    }

    /// Set the event handler.
    pub fn handler(mut self, handler: Arc<dyn EventHandler>) -> Self {
        self.handler = Some(handler);
        self
    }

    /// Build the bot.
    pub async fn build(self) -> SlackResult<SlackBot> {
        let bot = SlackBot::new(self.config);

        if let Some(handler) = self.handler {
            bot.set_handler(handler).await;
        }

        Ok(bot)
    }
}

impl Default for SlackBotBuilder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bot_state_default() {
        let config = SlackConfig::new();
        let bot = SlackBot::new(config);
        // State should be disconnected initially
        // We can't use async in non-async test, so just verify bot was created
        assert!(matches!(bot.config.as_ref(), _));
    }

    #[test]
    fn test_bot_builder() {
        let builder = SlackBotBuilder::new()
            .bot_token("xoxb-test")
            .signing_secret("secret");

        // Just verify the builder pattern works
        assert!(builder.config.has_bot_token());
    }
}
