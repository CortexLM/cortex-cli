//! Event handling for Slack integration.
//!
//! Processes incoming Slack events and routes them to appropriate handlers.

use crate::error::{SlackError, SlackResult};
use crate::types::*;
use crate::validation::extract_prompt_from_mention;
use async_trait::async_trait;
use std::sync::Arc;
use tracing::{debug, info, warn};

/// Processed Slack event with extracted context.
#[derive(Debug, Clone)]
pub struct SlackEvent {
    /// Event type.
    pub event_type: SlackEventType,
    /// Channel ID.
    pub channel: ChannelId,
    /// User who triggered the event.
    pub user: Option<UserId>,
    /// Message text (cleaned of mentions).
    pub text: String,
    /// Original raw text.
    pub raw_text: String,
    /// Message timestamp.
    pub ts: String,
    /// Thread timestamp (if in a thread).
    pub thread_ts: Option<ThreadTs>,
    /// Team ID.
    pub team_id: TeamId,
    /// Whether this is a direct message.
    pub is_dm: bool,
}

/// Types of Slack events we handle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlackEventType {
    /// Bot was mentioned in a channel.
    AppMention,
    /// Direct message to the bot.
    DirectMessage,
    /// Message in a channel (not a mention).
    ChannelMessage,
    /// Slash command invocation.
    SlashCommand,
}

impl SlackEvent {
    /// Create from an app mention event.
    pub fn from_app_mention(event: &AppMentionEvent, team_id: &str) -> Self {
        let text = extract_prompt_from_mention(&event.text);

        Self {
            event_type: SlackEventType::AppMention,
            channel: ChannelId::new(&event.channel),
            user: Some(UserId::new(&event.user)),
            text,
            raw_text: event.text.clone(),
            ts: event.ts.clone(),
            thread_ts: event.thread_ts.clone().map(ThreadTs::new),
            team_id: TeamId::new(team_id),
            is_dm: event.channel.starts_with('D'),
        }
    }

    /// Create from a message event.
    pub fn from_message(event: &MessageEvent, team_id: &str, is_mention: bool) -> Self {
        let is_dm = event.channel.starts_with('D');
        let event_type = if is_dm {
            SlackEventType::DirectMessage
        } else if is_mention {
            SlackEventType::AppMention
        } else {
            SlackEventType::ChannelMessage
        };

        let text = if is_mention {
            extract_prompt_from_mention(&event.text)
        } else {
            event.text.clone()
        };

        Self {
            event_type,
            channel: ChannelId::new(&event.channel),
            user: event.user.clone().map(UserId::new),
            text,
            raw_text: event.text.clone(),
            ts: event.ts.clone(),
            thread_ts: event.thread_ts.clone().map(ThreadTs::new),
            team_id: TeamId::new(team_id),
            is_dm,
        }
    }

    /// Create from a slash command.
    pub fn from_slash_command(cmd: &SlashCommandPayload) -> Self {
        Self {
            event_type: SlackEventType::SlashCommand,
            channel: ChannelId::new(&cmd.channel_id),
            user: Some(UserId::new(&cmd.user_id)),
            text: cmd.text.clone(),
            raw_text: format!("{} {}", cmd.command, cmd.text),
            ts: String::new(), // Commands don't have ts
            thread_ts: None,
            team_id: TeamId::new(&cmd.team_id),
            is_dm: cmd.channel_id.starts_with('D'),
        }
    }

    /// Get the thread to reply to (message ts or existing thread).
    pub fn reply_thread_ts(&self) -> Option<&str> {
        self.thread_ts
            .as_ref()
            .map(|t| t.as_str())
            .or(Some(&self.ts))
    }
}

/// Handler for Slack events.
#[async_trait]
pub trait EventHandler: Send + Sync {
    /// Handle an app mention event.
    async fn on_mention(&self, event: &SlackEvent) -> SlackResult<Option<String>>;

    /// Handle a direct message.
    async fn on_direct_message(&self, event: &SlackEvent) -> SlackResult<Option<String>>;

    /// Handle a slash command.
    async fn on_slash_command(
        &self,
        event: &SlackEvent,
        command: &str,
    ) -> SlackResult<SlashCommandResponse>;

    /// Called when an error occurs during event processing.
    async fn on_error(&self, event: &SlackEvent, error: &SlackError);
}

/// Event router that dispatches events to handlers.
pub struct EventRouter {
    handler: Arc<dyn EventHandler>,
    bot_user_id: Option<String>,
}

impl EventRouter {
    /// Create a new event router.
    pub fn new(handler: Arc<dyn EventHandler>) -> Self {
        Self {
            handler,
            bot_user_id: None,
        }
    }

    /// Set the bot user ID for mention detection.
    pub fn with_bot_user_id(mut self, user_id: impl Into<String>) -> Self {
        self.bot_user_id = Some(user_id.into());
        self
    }

    /// Set the bot user ID in place.
    pub fn set_bot_user_id(&mut self, user_id: impl Into<String>) {
        self.bot_user_id = Some(user_id.into());
    }

    /// Set the handler.
    pub fn set_handler(&mut self, handler: Arc<dyn EventHandler>) {
        self.handler = handler;
    }

    /// Route and handle an event callback.
    pub async fn route_event_callback(
        &self,
        payload: &EventCallbackPayload,
    ) -> SlackResult<Option<String>> {
        debug!(
            event_id = payload.event_id,
            team_id = payload.team_id,
            "Routing event callback"
        );

        match &payload.event {
            InnerEvent::AppMention(event) => {
                let slack_event = SlackEvent::from_app_mention(event, &payload.team_id);
                self.handle_event(&slack_event).await
            }
            InnerEvent::Message(event) => {
                // Skip bot messages to avoid loops
                if event.bot_id.is_some() {
                    debug!("Skipping bot message");
                    return Ok(None);
                }

                // Skip message subtypes (edits, deletes, etc.)
                if event.subtype.is_some() {
                    debug!(subtype = ?event.subtype, "Skipping message with subtype");
                    return Ok(None);
                }

                // Check if this is a mention of our bot
                let is_mention = self
                    .bot_user_id
                    .as_ref()
                    .map(|id| event.text.contains(&format!("<@{}>", id)))
                    .unwrap_or(false);

                let slack_event = SlackEvent::from_message(event, &payload.team_id, is_mention);

                // Only handle DMs and mentions
                if slack_event.is_dm || is_mention {
                    self.handle_event(&slack_event).await
                } else {
                    Ok(None)
                }
            }
        }
    }

    /// Route and handle a slash command.
    pub async fn route_slash_command(
        &self,
        payload: &SlashCommandPayload,
    ) -> SlackResult<SlashCommandResponse> {
        info!(
            command = payload.command,
            user = payload.user_name,
            channel = payload.channel_name,
            "Routing slash command"
        );

        let slack_event = SlackEvent::from_slash_command(payload);
        let command = payload.command.trim_start_matches('/');

        match self.handler.on_slash_command(&slack_event, command).await {
            Ok(response) => Ok(response),
            Err(e) => {
                self.handler.on_error(&slack_event, &e).await;
                Ok(SlashCommandResponse::text(format!(
                    "❌ Error: {}",
                    e.user_message()
                )))
            }
        }
    }

    /// Handle a single event.
    async fn handle_event(&self, event: &SlackEvent) -> SlackResult<Option<String>> {
        let result = match event.event_type {
            SlackEventType::AppMention => self.handler.on_mention(event).await,
            SlackEventType::DirectMessage => self.handler.on_direct_message(event).await,
            SlackEventType::ChannelMessage => {
                // Channel messages are handled by on_mention if they contain a mention
                Ok(None)
            }
            SlackEventType::SlashCommand => {
                // Slash commands are handled separately via route_slash_command
                Ok(None)
            }
        };

        match result {
            Ok(response) => Ok(response),
            Err(e) => {
                warn!(error = %e, "Event handler error");
                self.handler.on_error(event, &e).await;
                Err(e)
            }
        }
    }
}

/// Default event handler that logs events but doesn't process them.
pub struct NoOpEventHandler;

#[async_trait]
impl EventHandler for NoOpEventHandler {
    async fn on_mention(&self, event: &SlackEvent) -> SlackResult<Option<String>> {
        info!(
            channel = %event.channel,
            text = event.text,
            "Received mention (no-op handler)"
        );
        Ok(None)
    }

    async fn on_direct_message(&self, event: &SlackEvent) -> SlackResult<Option<String>> {
        info!(
            channel = %event.channel,
            text = event.text,
            "Received DM (no-op handler)"
        );
        Ok(None)
    }

    async fn on_slash_command(
        &self,
        event: &SlackEvent,
        command: &str,
    ) -> SlackResult<SlashCommandResponse> {
        info!(
            command = command,
            text = event.text,
            "Received slash command (no-op handler)"
        );
        Ok(SlashCommandResponse::text(
            "Command received but not processed.",
        ))
    }

    async fn on_error(&self, _event: &SlackEvent, error: &SlackError) {
        warn!(error = %error, "Event processing error");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_slack_event_from_app_mention() {
        let mention = AppMentionEvent {
            user: "U123".to_string(),
            text: "<@UBOT> do something".to_string(),
            ts: "1234567890.123456".to_string(),
            channel: "C456".to_string(),
            event_ts: "1234567890.123456".to_string(),
            thread_ts: None,
        };

        let event = SlackEvent::from_app_mention(&mention, "T789");

        assert_eq!(event.event_type, SlackEventType::AppMention);
        assert_eq!(event.channel.as_str(), "C456");
        assert_eq!(event.user.unwrap().as_str(), "U123");
        assert_eq!(event.text, "do something");
        assert!(!event.is_dm);
    }

    #[test]
    fn test_slack_event_from_dm() {
        let message = MessageEvent {
            user: Some("U123".to_string()),
            text: "Hello bot".to_string(),
            ts: "1234567890.123456".to_string(),
            channel: "D456".to_string(), // DM channel starts with D
            event_ts: "1234567890.123456".to_string(),
            thread_ts: None,
            subtype: None,
            bot_id: None,
        };

        let event = SlackEvent::from_message(&message, "T789", false);

        assert_eq!(event.event_type, SlackEventType::DirectMessage);
        assert!(event.is_dm);
        assert_eq!(event.text, "Hello bot");
    }

    #[test]
    fn test_reply_thread_ts() {
        // Without thread_ts, should return message ts
        let event = SlackEvent {
            event_type: SlackEventType::AppMention,
            channel: ChannelId::new("C123"),
            user: Some(UserId::new("U123")),
            text: "test".to_string(),
            raw_text: "test".to_string(),
            ts: "1234567890.123456".to_string(),
            thread_ts: None,
            team_id: TeamId::new("T123"),
            is_dm: false,
        };

        assert_eq!(event.reply_thread_ts(), Some("1234567890.123456"));

        // With thread_ts, should return thread_ts
        let event_with_thread = SlackEvent {
            thread_ts: Some(ThreadTs::new("1111111111.111111")),
            ..event
        };

        assert_eq!(
            event_with_thread.reply_thread_ts(),
            Some("1111111111.111111")
        );
    }
}
