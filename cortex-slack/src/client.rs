//! Slack API client implementation.
//!
//! Provides type-safe HTTP client for Slack Web API with automatic
//! retry logic, rate limit handling, and error parsing.

use crate::USER_AGENT;
use crate::config::SLACK_API_BASE;
use crate::error::{SlackError, SlackResult};
use crate::types::*;
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, HeaderMap, HeaderValue};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::time::Duration;
use tracing::{debug, trace, warn};

/// Default request timeout.
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

/// Maximum number of retries for retryable errors.
const MAX_RETRIES: u32 = 3;

/// Slack Web API client.
#[derive(Clone)]
pub struct SlackClient {
    client: reqwest::Client,
    token: String,
    base_url: String,
}

impl SlackClient {
    /// Create a new Slack client with the given bot token.
    pub fn new(bot_token: impl Into<String>) -> SlackResult<Self> {
        let token = bot_token.into();

        let client = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(DEFAULT_TIMEOUT)
            .build()
            .map_err(|e| SlackError::Internal(format!("Failed to create HTTP client: {}", e)))?;

        Ok(Self {
            client,
            token,
            base_url: SLACK_API_BASE.to_string(),
        })
    }

    /// Create a client with custom timeout.
    pub fn with_timeout(bot_token: impl Into<String>, timeout: Duration) -> SlackResult<Self> {
        let token = bot_token.into();

        let client = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(timeout)
            .build()
            .map_err(|e| SlackError::Internal(format!("Failed to create HTTP client: {}", e)))?;

        Ok(Self {
            client,
            token,
            base_url: SLACK_API_BASE.to_string(),
        })
    }

    // ============================================
    // Chat Methods
    // ============================================

    /// Post a message to a channel.
    pub async fn chat_post_message(
        &self,
        channel: &str,
        text: &str,
        thread_ts: Option<&str>,
        blocks: Option<Vec<Block>>,
    ) -> SlackResult<PostMessageResponse> {
        #[derive(Serialize)]
        struct Request<'a> {
            channel: &'a str,
            text: &'a str,
            #[serde(skip_serializing_if = "Option::is_none")]
            thread_ts: Option<&'a str>,
            #[serde(skip_serializing_if = "Option::is_none")]
            blocks: Option<Vec<Block>>,
        }

        let req = Request {
            channel,
            text,
            thread_ts,
            blocks,
        };

        self.post("chat.postMessage", &req).await
    }

    /// Post a message with just text (convenience method).
    pub async fn send_message(
        &self,
        channel: &str,
        text: &str,
    ) -> SlackResult<PostMessageResponse> {
        self.chat_post_message(channel, text, None, None).await
    }

    /// Reply to a thread.
    pub async fn send_reply(
        &self,
        channel: &str,
        thread_ts: &str,
        text: &str,
    ) -> SlackResult<PostMessageResponse> {
        self.chat_post_message(channel, text, Some(thread_ts), None)
            .await
    }

    /// Update an existing message.
    pub async fn chat_update(
        &self,
        channel: &str,
        ts: &str,
        text: &str,
        blocks: Option<Vec<Block>>,
    ) -> SlackResult<PostMessageResponse> {
        #[derive(Serialize)]
        struct Request<'a> {
            channel: &'a str,
            ts: &'a str,
            text: &'a str,
            #[serde(skip_serializing_if = "Option::is_none")]
            blocks: Option<Vec<Block>>,
        }

        let req = Request {
            channel,
            ts,
            text,
            blocks,
        };

        self.post("chat.update", &req).await
    }

    /// Delete a message.
    pub async fn chat_delete(&self, channel: &str, ts: &str) -> SlackResult<()> {
        #[derive(Serialize)]
        struct Request<'a> {
            channel: &'a str,
            ts: &'a str,
        }

        let req = Request { channel, ts };
        let _: serde_json::Value = self.post("chat.delete", &req).await?;
        Ok(())
    }

    // ============================================
    // User Methods
    // ============================================

    /// Get information about a user.
    pub async fn users_info(&self, user_id: &str) -> SlackResult<UserInfo> {
        #[derive(Deserialize)]
        struct Response {
            user: UserInfo,
        }

        let url = format!("{}?user={}", self.endpoint("users.info"), user_id);
        let resp: Response = self.get(&url).await?;
        Ok(resp.user)
    }

    /// Get the current bot user info.
    pub async fn auth_test(&self) -> SlackResult<AuthTestResponse> {
        self.post_empty("auth.test").await
    }

    // ============================================
    // Channel Methods
    // ============================================

    /// Get information about a channel.
    pub async fn conversations_info(&self, channel: &str) -> SlackResult<ChannelInfo> {
        #[derive(Deserialize)]
        struct Response {
            channel: ChannelInfo,
        }

        let url = format!(
            "{}?channel={}",
            self.endpoint("conversations.info"),
            channel
        );
        let resp: Response = self.get(&url).await?;
        Ok(resp.channel)
    }

    /// List channels the bot is a member of.
    pub async fn conversations_list(&self) -> SlackResult<Vec<ChannelInfo>> {
        #[derive(Deserialize)]
        struct Response {
            channels: Vec<ChannelInfo>,
        }

        let url = format!(
            "{}?exclude_archived=true&types=public_channel,private_channel,im,mpim",
            self.endpoint("conversations.list")
        );
        let resp: Response = self.get(&url).await?;
        Ok(resp.channels)
    }

    /// Get conversation history.
    pub async fn conversations_history(
        &self,
        channel: &str,
        limit: Option<u32>,
    ) -> SlackResult<Vec<MessageInfo>> {
        #[derive(Deserialize)]
        struct Response {
            messages: Vec<MessageInfo>,
        }

        let limit = limit.unwrap_or(100);
        let url = format!(
            "{}?channel={}&limit={}",
            self.endpoint("conversations.history"),
            channel,
            limit
        );
        let resp: Response = self.get(&url).await?;
        Ok(resp.messages)
    }

    // ============================================
    // Reactions Methods
    // ============================================

    /// Add a reaction to a message.
    pub async fn reactions_add(
        &self,
        channel: &str,
        timestamp: &str,
        name: &str,
    ) -> SlackResult<()> {
        #[derive(Serialize)]
        struct Request<'a> {
            channel: &'a str,
            timestamp: &'a str,
            name: &'a str,
        }

        let req = Request {
            channel,
            timestamp,
            name,
        };
        let _: serde_json::Value = self.post("reactions.add", &req).await?;
        Ok(())
    }

    /// Remove a reaction from a message.
    pub async fn reactions_remove(
        &self,
        channel: &str,
        timestamp: &str,
        name: &str,
    ) -> SlackResult<()> {
        #[derive(Serialize)]
        struct Request<'a> {
            channel: &'a str,
            timestamp: &'a str,
            name: &'a str,
        }

        let req = Request {
            channel,
            timestamp,
            name,
        };
        let _: serde_json::Value = self.post("reactions.remove", &req).await?;
        Ok(())
    }

    // ============================================
    // Response URL (for slash commands)
    // ============================================

    /// Send a delayed response to a slash command.
    pub async fn send_response_url(
        &self,
        response_url: &str,
        response: &SlashCommandResponse,
    ) -> SlackResult<()> {
        debug!(url = response_url, "Sending delayed response");

        let resp = self
            .client
            .post(response_url)
            .header(CONTENT_TYPE, "application/json")
            .json(response)
            .send()
            .await?;

        if !resp.status().is_success() {
            return Err(SlackError::RequestFailed(format!(
                "Response URL request failed: {}",
                resp.status()
            )));
        }

        Ok(())
    }

    // ============================================
    // Internal HTTP Methods
    // ============================================

    fn endpoint(&self, method: &str) -> String {
        format!("{}/{}", self.base_url, method)
    }

    fn auth_headers(&self) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(
            AUTHORIZATION,
            HeaderValue::from_str(&format!("Bearer {}", self.token)).unwrap(),
        );
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        headers
    }

    async fn get<T: DeserializeOwned>(&self, url: &str) -> SlackResult<T> {
        self.request_with_retry(|| async {
            let resp = self
                .client
                .get(url)
                .headers(self.auth_headers())
                .send()
                .await?;

            self.handle_response(resp).await
        })
        .await
    }

    async fn post<T, R>(&self, method: &str, body: &T) -> SlackResult<R>
    where
        T: Serialize + ?Sized,
        R: DeserializeOwned,
    {
        let url = self.endpoint(method);

        self.request_with_retry(|| async {
            let resp = self
                .client
                .post(&url)
                .headers(self.auth_headers())
                .json(body)
                .send()
                .await?;

            self.handle_response(resp).await
        })
        .await
    }

    async fn post_empty<R: DeserializeOwned>(&self, method: &str) -> SlackResult<R> {
        let url = self.endpoint(method);

        self.request_with_retry(|| async {
            let resp = self
                .client
                .post(&url)
                .headers(self.auth_headers())
                .send()
                .await?;

            self.handle_response(resp).await
        })
        .await
    }

    async fn handle_response<T: DeserializeOwned>(
        &self,
        resp: reqwest::Response,
    ) -> SlackResult<T> {
        let status = resp.status();

        // Handle rate limiting
        if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
            let retry_after = resp
                .headers()
                .get("Retry-After")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse().ok())
                .unwrap_or(30);

            return Err(SlackError::RateLimited { retry_after });
        }

        // Parse response body
        let body = resp.text().await?;
        trace!(body = body, "Slack API response");

        // Try to parse as Slack API response
        let api_response: SlackApiResponse<T> = serde_json::from_str(&body).map_err(|e| {
            SlackError::InvalidResponse(format!(
                "JSON parse error: {} - Body: {}",
                e,
                &body[..body.len().min(200)]
            ))
        })?;

        if !api_response.ok {
            let error = api_response.error.unwrap_or_else(|| "unknown".to_string());
            let message = api_response.error_message.unwrap_or_else(|| error.clone());

            // Map common errors to specific error types
            return Err(match error.as_str() {
                "token_expired" | "token_revoked" | "invalid_auth" => SlackError::TokenExpired,
                "channel_not_found" => SlackError::ChannelNotFound(message),
                "user_not_found" => SlackError::UserNotFound(message),
                "ratelimited" => SlackError::RateLimited { retry_after: 30 },
                _ => SlackError::ApiError {
                    code: error,
                    message,
                },
            });
        }

        api_response
            .data
            .ok_or_else(|| SlackError::InvalidResponse("Missing response data".to_string()))
    }

    async fn request_with_retry<F, Fut, T>(&self, request_fn: F) -> SlackResult<T>
    where
        F: Fn() -> Fut,
        Fut: std::future::Future<Output = SlackResult<T>>,
    {
        let mut last_error = None;

        for attempt in 0..MAX_RETRIES {
            match request_fn().await {
                Ok(result) => return Ok(result),
                Err(e) if e.is_retryable() => {
                    let delay = e.retry_delay_secs().unwrap_or(5);
                    warn!(
                        attempt = attempt + 1,
                        max_retries = MAX_RETRIES,
                        delay = delay,
                        error = %e,
                        "Request failed, retrying"
                    );
                    tokio::time::sleep(Duration::from_secs(delay)).await;
                    last_error = Some(e);
                }
                Err(e) => return Err(e),
            }
        }

        Err(last_error.unwrap_or(SlackError::Internal("Max retries exceeded".to_string())))
    }
}

/// Auth test response.
#[derive(Debug, Clone, Deserialize)]
pub struct AuthTestResponse {
    /// The authenticated URL.
    pub url: String,
    /// Team name.
    pub team: String,
    /// User name.
    pub user: String,
    /// Team ID.
    pub team_id: String,
    /// User ID.
    pub user_id: String,
    /// Bot ID (if bot token).
    #[serde(default)]
    pub bot_id: Option<String>,
    /// Whether this is an enterprise grid.
    #[serde(default)]
    pub is_enterprise_install: bool,
}

impl std::fmt::Debug for SlackClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SlackClient")
            .field("base_url", &self.base_url)
            .field("token", &"[REDACTED]")
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_client_creation() {
        let client = SlackClient::new("xoxb-test-token").unwrap();
        assert_eq!(client.base_url, SLACK_API_BASE);
    }

    #[test]
    fn test_endpoint_construction() {
        let client = SlackClient::new("xoxb-test").unwrap();
        let url = client.endpoint("chat.postMessage");
        assert_eq!(url, "https://slack.com/api/chat.postMessage");
    }

    #[test]
    fn test_client_debug_redacts_token() {
        let client = SlackClient::new("xoxb-secret-token").unwrap();
        let debug_str = format!("{:?}", client);
        assert!(!debug_str.contains("xoxb-secret-token"));
        assert!(debug_str.contains("[REDACTED]"));
    }
}
