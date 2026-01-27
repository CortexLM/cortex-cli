//! Common types for Slack integration.
//!
//! Contains type definitions for Slack API responses, events, and messages.

use serde::{Deserialize, Serialize};

// ============================================
// Channel Types
// ============================================

/// Slack channel identifier.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ChannelId(pub String);

impl ChannelId {
    /// Create a new channel ID.
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// Check if this is a direct message channel.
    pub fn is_dm(&self) -> bool {
        self.0.starts_with('D')
    }

    /// Check if this is a public channel.
    pub fn is_public(&self) -> bool {
        self.0.starts_with('C')
    }

    /// Check if this is a private channel.
    pub fn is_private(&self) -> bool {
        self.0.starts_with('G')
    }

    /// Get the raw ID string.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for ChannelId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl From<String> for ChannelId {
    fn from(s: String) -> Self {
        Self(s)
    }
}

impl From<&str> for ChannelId {
    fn from(s: &str) -> Self {
        Self(s.to_string())
    }
}

// ============================================
// User Types
// ============================================

/// Slack user identifier.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct UserId(pub String);

impl UserId {
    /// Create a new user ID.
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// Get the raw ID string.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for UserId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl From<String> for UserId {
    fn from(s: String) -> Self {
        Self(s)
    }
}

impl From<&str> for UserId {
    fn from(s: &str) -> Self {
        Self(s.to_string())
    }
}

// ============================================
// Team Types
// ============================================

/// Slack team/workspace identifier.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TeamId(pub String);

impl TeamId {
    /// Create a new team ID.
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// Get the raw ID string.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for TeamId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl From<String> for TeamId {
    fn from(s: String) -> Self {
        Self(s)
    }
}

impl From<&str> for TeamId {
    fn from(s: &str) -> Self {
        Self(s.to_string())
    }
}

// ============================================
// Message Types
// ============================================

/// Thread timestamp identifier.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ThreadTs(pub String);

impl ThreadTs {
    /// Create a new thread timestamp.
    pub fn new(ts: impl Into<String>) -> Self {
        Self(ts.into())
    }

    /// Get the raw timestamp string.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for ThreadTs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl From<String> for ThreadTs {
    fn from(s: String) -> Self {
        Self(s)
    }
}

impl From<&str> for ThreadTs {
    fn from(s: &str) -> Self {
        Self(s.to_string())
    }
}

// ============================================
// API Response Types
// ============================================

/// Generic Slack API response wrapper.
#[derive(Debug, Clone, Deserialize)]
pub struct SlackApiResponse<T> {
    /// Whether the request was successful.
    pub ok: bool,
    /// Error code if not ok.
    #[serde(default)]
    pub error: Option<String>,
    /// Error message for user display.
    #[serde(default)]
    pub error_message: Option<String>,
    /// Response data.
    #[serde(flatten)]
    pub data: Option<T>,
}

impl<T> SlackApiResponse<T> {
    /// Check if the response indicates success.
    pub fn is_ok(&self) -> bool {
        self.ok
    }

    /// Get the error message.
    pub fn error_message(&self) -> Option<&str> {
        self.error.as_deref()
    }
}

/// Chat post message response.
#[derive(Debug, Clone, Deserialize)]
pub struct PostMessageResponse {
    /// Channel the message was posted to.
    pub channel: String,
    /// Message timestamp.
    pub ts: String,
    /// The posted message.
    #[serde(default)]
    pub message: Option<MessageInfo>,
}

/// Message information in API responses.
#[derive(Debug, Clone, Deserialize)]
pub struct MessageInfo {
    /// Message type.
    #[serde(rename = "type")]
    pub message_type: String,
    /// User who posted the message.
    #[serde(default)]
    pub user: Option<String>,
    /// Message text.
    pub text: String,
    /// Message timestamp.
    pub ts: String,
    /// Thread timestamp (if in a thread).
    #[serde(default)]
    pub thread_ts: Option<String>,
}

/// User info from API.
#[derive(Debug, Clone, Deserialize)]
pub struct UserInfo {
    /// User ID.
    pub id: String,
    /// Team ID.
    #[serde(default)]
    pub team_id: Option<String>,
    /// User name.
    pub name: String,
    /// Real name.
    #[serde(default)]
    pub real_name: Option<String>,
    /// Profile information.
    #[serde(default)]
    pub profile: Option<UserProfile>,
    /// Whether the user is a bot.
    #[serde(default)]
    pub is_bot: bool,
    /// Whether the user is the app user.
    #[serde(default)]
    pub is_app_user: bool,
}

/// User profile information.
#[derive(Debug, Clone, Deserialize)]
pub struct UserProfile {
    /// Display name.
    #[serde(default)]
    pub display_name: Option<String>,
    /// Email address.
    #[serde(default)]
    pub email: Option<String>,
    /// Profile image URL.
    #[serde(default)]
    pub image_72: Option<String>,
}

/// Channel info from API.
#[derive(Debug, Clone, Deserialize)]
pub struct ChannelInfo {
    /// Channel ID.
    pub id: String,
    /// Channel name.
    pub name: String,
    /// Whether it's a channel.
    #[serde(default)]
    pub is_channel: bool,
    /// Whether it's a group.
    #[serde(default)]
    pub is_group: bool,
    /// Whether it's an IM.
    #[serde(default)]
    pub is_im: bool,
    /// Whether it's private.
    #[serde(default)]
    pub is_private: bool,
    /// Whether the bot is a member.
    #[serde(default)]
    pub is_member: bool,
}

// ============================================
// OAuth Types
// ============================================

/// OAuth access response.
#[derive(Debug, Clone, Deserialize)]
pub struct OAuthAccessResponse {
    /// Access token.
    pub access_token: String,
    /// Token type (usually "bot").
    pub token_type: String,
    /// Scopes granted.
    pub scope: String,
    /// Bot user ID.
    #[serde(default)]
    pub bot_user_id: Option<String>,
    /// App ID.
    #[serde(default)]
    pub app_id: Option<String>,
    /// Team information.
    #[serde(default)]
    pub team: Option<TeamInfo>,
    /// Authed user information.
    #[serde(default)]
    pub authed_user: Option<AuthedUser>,
    /// Refresh token for token refresh flow.
    #[serde(default)]
    pub refresh_token: Option<String>,
    /// Token expiration time in seconds.
    #[serde(default)]
    pub expires_in: Option<i64>,
}

/// Team information in OAuth response.
#[derive(Debug, Clone, Deserialize)]
pub struct TeamInfo {
    /// Team ID.
    pub id: String,
    /// Team name.
    #[serde(default)]
    pub name: Option<String>,
}

/// Authed user information in OAuth response.
#[derive(Debug, Clone, Deserialize)]
pub struct AuthedUser {
    /// User ID.
    pub id: String,
    /// User-level scopes.
    #[serde(default)]
    pub scope: Option<String>,
    /// User access token (if requested).
    #[serde(default)]
    pub access_token: Option<String>,
    /// User token type.
    #[serde(default)]
    pub token_type: Option<String>,
}

/// Device code authorization response.
#[derive(Debug, Clone, Deserialize)]
pub struct DeviceAuthResponse {
    /// Device code for polling.
    pub device_code: String,
    /// User code to display.
    pub user_code: String,
    /// Verification URL for user to visit.
    pub verification_uri: String,
    /// Complete verification URL with user code.
    #[serde(default)]
    pub verification_uri_complete: Option<String>,
    /// Expiration time in seconds.
    pub expires_in: i64,
    /// Polling interval in seconds.
    pub interval: i64,
}

/// Device code token response.
#[derive(Debug, Clone, Deserialize)]
pub struct DeviceTokenResponse {
    /// Access token (present on success).
    #[serde(default)]
    pub access_token: Option<String>,
    /// Token type.
    #[serde(default)]
    pub token_type: Option<String>,
    /// Scopes granted.
    #[serde(default)]
    pub scope: Option<String>,
    /// Refresh token.
    #[serde(default)]
    pub refresh_token: Option<String>,
    /// Expiration time in seconds.
    #[serde(default)]
    pub expires_in: Option<i64>,
    /// Error code (for pending/slow_down/etc).
    #[serde(default)]
    pub error: Option<String>,
    /// Error description.
    #[serde(default)]
    pub error_description: Option<String>,
}

// ============================================
// Block Kit Types
// ============================================

/// Slack Block element.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Block {
    /// Section block.
    #[serde(rename = "section")]
    Section(SectionBlock),
    /// Header block.
    #[serde(rename = "header")]
    Header(HeaderBlock),
    /// Divider block.
    #[serde(rename = "divider")]
    Divider(DividerBlock),
    /// Context block.
    #[serde(rename = "context")]
    Context(ContextBlock),
    /// Actions block.
    #[serde(rename = "actions")]
    Actions(ActionsBlock),
}

/// Section block content.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SectionBlock {
    /// Text content.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<TextObject>,
    /// Block ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub block_id: Option<String>,
    /// Fields (for multi-column layout).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fields: Option<Vec<TextObject>>,
    /// Accessory element.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accessory: Option<serde_json::Value>,
}

/// Header block content.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeaderBlock {
    /// Header text.
    pub text: TextObject,
    /// Block ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub block_id: Option<String>,
}

/// Divider block (no content).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DividerBlock {
    /// Block ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub block_id: Option<String>,
}

/// Context block content.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContextBlock {
    /// Context elements (text or images).
    pub elements: Vec<ContextElement>,
    /// Block ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub block_id: Option<String>,
}

/// Context block element.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ContextElement {
    /// Plain text element.
    #[serde(rename = "plain_text")]
    PlainText { text: String },
    /// Markdown text element.
    #[serde(rename = "mrkdwn")]
    Mrkdwn { text: String },
    /// Image element.
    #[serde(rename = "image")]
    Image { image_url: String, alt_text: String },
}

/// Actions block content.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionsBlock {
    /// Action elements.
    pub elements: Vec<serde_json::Value>,
    /// Block ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub block_id: Option<String>,
}

/// Text object for blocks.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextObject {
    /// Text type: "plain_text" or "mrkdwn".
    #[serde(rename = "type")]
    pub text_type: String,
    /// Text content.
    pub text: String,
    /// Whether to render emoji codes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub emoji: Option<bool>,
}

impl TextObject {
    /// Create a plain text object.
    pub fn plain_text(text: impl Into<String>) -> Self {
        Self {
            text_type: "plain_text".to_string(),
            text: text.into(),
            emoji: Some(true),
        }
    }

    /// Create a markdown text object.
    pub fn mrkdwn(text: impl Into<String>) -> Self {
        Self {
            text_type: "mrkdwn".to_string(),
            text: text.into(),
            emoji: None,
        }
    }
}

// ============================================
// Event Types (for incoming events)
// ============================================

/// Wrapper for all incoming Slack events.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type")]
pub enum SlackEventWrapper {
    /// URL verification challenge.
    #[serde(rename = "url_verification")]
    UrlVerification { challenge: String, token: String },
    /// Event callback.
    #[serde(rename = "event_callback")]
    EventCallback(EventCallbackPayload),
}

/// Event callback payload.
#[derive(Debug, Clone, Deserialize)]
pub struct EventCallbackPayload {
    /// Event ID.
    pub event_id: String,
    /// Event time.
    pub event_time: i64,
    /// Team ID.
    pub team_id: String,
    /// API app ID.
    pub api_app_id: String,
    /// The actual event.
    pub event: InnerEvent,
    /// Event context (for Socket Mode).
    #[serde(default)]
    pub event_context: Option<String>,
}

/// Inner event types.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type")]
pub enum InnerEvent {
    /// App mention event.
    #[serde(rename = "app_mention")]
    AppMention(AppMentionEvent),
    /// Message event.
    #[serde(rename = "message")]
    Message(MessageEvent),
}

/// App mention event data.
#[derive(Debug, Clone, Deserialize)]
pub struct AppMentionEvent {
    /// User who mentioned the app.
    pub user: String,
    /// Message text.
    pub text: String,
    /// Message timestamp.
    pub ts: String,
    /// Channel ID.
    pub channel: String,
    /// Event timestamp.
    pub event_ts: String,
    /// Thread timestamp (if in thread).
    #[serde(default)]
    pub thread_ts: Option<String>,
}

/// Message event data.
#[derive(Debug, Clone, Deserialize)]
pub struct MessageEvent {
    /// User who sent the message (absent for bot messages).
    #[serde(default)]
    pub user: Option<String>,
    /// Message text.
    pub text: String,
    /// Message timestamp.
    pub ts: String,
    /// Channel ID.
    pub channel: String,
    /// Event timestamp.
    pub event_ts: String,
    /// Thread timestamp (if in thread).
    #[serde(default)]
    pub thread_ts: Option<String>,
    /// Subtype (message_changed, bot_message, etc.).
    #[serde(default)]
    pub subtype: Option<String>,
    /// Bot ID (if from a bot).
    #[serde(default)]
    pub bot_id: Option<String>,
}

// ============================================
// Command Types
// ============================================

/// Slash command payload.
#[derive(Debug, Clone, Deserialize)]
pub struct SlashCommandPayload {
    /// Token for verification (deprecated, use signature).
    pub token: String,
    /// Team ID.
    pub team_id: String,
    /// Team domain.
    pub team_domain: String,
    /// Channel ID.
    pub channel_id: String,
    /// Channel name.
    pub channel_name: String,
    /// User ID.
    pub user_id: String,
    /// User name.
    pub user_name: String,
    /// Command (e.g., "/cortex").
    pub command: String,
    /// Command text after the command.
    pub text: String,
    /// Response URL for delayed responses.
    pub response_url: String,
    /// Trigger ID for dialogs.
    pub trigger_id: String,
    /// API app ID.
    pub api_app_id: String,
}

/// Response type for slash commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResponseType {
    /// Response visible only to the user.
    Ephemeral,
    /// Response visible to all in channel.
    InChannel,
}

impl Default for ResponseType {
    fn default() -> Self {
        Self::Ephemeral
    }
}

/// Slash command response.
#[derive(Debug, Clone, Serialize)]
pub struct SlashCommandResponse {
    /// Response type.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub response_type: Option<ResponseType>,
    /// Response text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Block content.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blocks: Option<Vec<Block>>,
    /// Replace original message.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replace_original: Option<bool>,
    /// Delete original message.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delete_original: Option<bool>,
}

impl SlashCommandResponse {
    /// Create a simple text response.
    pub fn text(text: impl Into<String>) -> Self {
        Self {
            response_type: None,
            text: Some(text.into()),
            blocks: None,
            replace_original: None,
            delete_original: None,
        }
    }

    /// Create a response with blocks.
    pub fn blocks(blocks: Vec<Block>) -> Self {
        Self {
            response_type: None,
            text: None,
            blocks: Some(blocks),
            replace_original: None,
            delete_original: None,
        }
    }

    /// Set response type to in_channel (visible to all).
    pub fn in_channel(mut self) -> Self {
        self.response_type = Some(ResponseType::InChannel);
        self
    }

    /// Set response type to ephemeral (visible only to user).
    pub fn ephemeral(mut self) -> Self {
        self.response_type = Some(ResponseType::Ephemeral);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_channel_id_types() {
        assert!(ChannelId::new("D123").is_dm());
        assert!(ChannelId::new("C123").is_public());
        assert!(ChannelId::new("G123").is_private());
    }

    #[test]
    fn test_text_object() {
        let plain = TextObject::plain_text("Hello");
        assert_eq!(plain.text_type, "plain_text");

        let mrkdwn = TextObject::mrkdwn("*bold*");
        assert_eq!(mrkdwn.text_type, "mrkdwn");
    }

    #[test]
    fn test_slash_command_response() {
        let resp = SlashCommandResponse::text("Hello").in_channel();
        assert_eq!(resp.response_type, Some(ResponseType::InChannel));
        assert_eq!(resp.text, Some("Hello".to_string()));
    }
}
