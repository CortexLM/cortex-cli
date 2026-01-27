//! Slash command handlers for Slack.
//!
//! Implements handlers for /cortex and related slash commands.

use crate::error::SlackResult;
use crate::types::*;

/// Supported slash commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlackCommand {
    /// /cortex <prompt> - General AI assistant.
    Cortex,
    /// /cortex-review <url> - Code review.
    CortexReview,
    /// /cortex-help - Show help.
    CortexHelp,
    /// Unknown command.
    Unknown,
}

impl SlackCommand {
    /// Parse a command name.
    pub fn parse(name: &str) -> Self {
        match name.to_lowercase().as_str() {
            "cortex" => Self::Cortex,
            "cortex-review" => Self::CortexReview,
            "cortex-help" => Self::CortexHelp,
            _ => Self::Unknown,
        }
    }
}

/// Handler for slash commands.
pub struct SlashCommandHandler;

impl SlashCommandHandler {
    /// Create a new handler.
    pub fn new() -> Self {
        Self
    }

    /// Handle a slash command and return the immediate response.
    ///
    /// For long-running operations, this returns an acknowledgment
    /// and the actual work should be done asynchronously with
    /// a delayed response sent to the response_url.
    pub fn handle(&self, payload: &SlashCommandPayload) -> SlackResult<SlashCommandResponse> {
        let command = SlackCommand::parse(&payload.command.trim_start_matches('/'));

        match command {
            SlackCommand::CortexHelp => self.handle_help(),
            SlackCommand::Cortex => self.handle_cortex(payload),
            SlackCommand::CortexReview => self.handle_review(payload),
            SlackCommand::Unknown => self.handle_unknown(&payload.command),
        }
    }

    fn handle_help(&self) -> SlackResult<SlashCommandResponse> {
        let help_text = r#"*Cortex Slack Commands*

`/cortex <prompt>` - Ask Cortex to help with any coding task
`/cortex-review <pr-url>` - Request a code review for a PR
`/cortex-help` - Show this help message

*Examples:*
• `/cortex explain this error: TypeError: undefined is not a function`
• `/cortex write a function to parse JSON in Rust`
• `/cortex-review https://github.com/org/repo/pull/123`

*Mentions:*
You can also mention @Cortex in any channel to ask questions directly."#;

        Ok(SlashCommandResponse::text(help_text).ephemeral())
    }

    fn handle_cortex(&self, payload: &SlashCommandPayload) -> SlackResult<SlashCommandResponse> {
        if payload.text.trim().is_empty() {
            return Ok(SlashCommandResponse::text(
                "Please provide a prompt. Example: `/cortex explain this code`",
            )
            .ephemeral());
        }

        // Return acknowledgment - actual processing happens async
        Ok(SlashCommandResponse::text("🔄 Processing your request...").in_channel())
    }

    fn handle_review(&self, payload: &SlashCommandPayload) -> SlackResult<SlashCommandResponse> {
        let url = payload.text.trim();

        if url.is_empty() {
            return Ok(SlashCommandResponse::text(
                "Please provide a PR URL. Example: `/cortex-review https://github.com/org/repo/pull/123`",
            )
            .ephemeral());
        }

        // Validate URL looks like a PR
        if !is_valid_pr_url(url) {
            return Ok(SlashCommandResponse::text(
                "Please provide a valid GitHub or GitLab PR/MR URL.",
            )
            .ephemeral());
        }

        // Return acknowledgment
        Ok(SlashCommandResponse::text(format!("📝 Starting review of: {}", url)).in_channel())
    }

    fn handle_unknown(&self, command: &str) -> SlackResult<SlashCommandResponse> {
        Ok(SlashCommandResponse::text(format!(
            "Unknown command: {}. Try `/cortex-help` for available commands.",
            command
        ))
        .ephemeral())
    }
}

impl Default for SlashCommandHandler {
    fn default() -> Self {
        Self::new()
    }
}

/// Validate a URL looks like a PR/MR URL.
fn is_valid_pr_url(url: &str) -> bool {
    let url_lower = url.to_lowercase();

    // GitHub PR
    if url_lower.contains("github.com") && url_lower.contains("/pull/") {
        return true;
    }

    // GitLab MR
    if url_lower.contains("gitlab") && url_lower.contains("/merge_requests/") {
        return true;
    }

    // Bitbucket PR
    if url_lower.contains("bitbucket") && url_lower.contains("/pull-requests/") {
        return true;
    }

    false
}

/// Context for async command processing.
#[derive(Debug, Clone)]
pub struct CommandContext {
    /// Team ID.
    pub team_id: String,
    /// Channel ID.
    pub channel_id: String,
    /// User ID.
    pub user_id: String,
    /// Command text/prompt.
    pub text: String,
    /// Response URL for delayed responses.
    pub response_url: String,
    /// Trigger ID (for modals).
    pub trigger_id: String,
}

impl From<&SlashCommandPayload> for CommandContext {
    fn from(payload: &SlashCommandPayload) -> Self {
        Self {
            team_id: payload.team_id.clone(),
            channel_id: payload.channel_id.clone(),
            user_id: payload.user_id.clone(),
            text: payload.text.clone(),
            response_url: payload.response_url.clone(),
            trigger_id: payload.trigger_id.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_command() {
        assert_eq!(SlackCommand::parse("cortex"), SlackCommand::Cortex);
        assert_eq!(
            SlackCommand::parse("cortex-review"),
            SlackCommand::CortexReview
        );
        assert_eq!(SlackCommand::parse("cortex-help"), SlackCommand::CortexHelp);
        assert_eq!(SlackCommand::parse("unknown"), SlackCommand::Unknown);
        assert_eq!(SlackCommand::parse("CORTEX"), SlackCommand::Cortex);
    }

    #[test]
    fn test_is_valid_pr_url() {
        assert!(is_valid_pr_url("https://github.com/org/repo/pull/123"));
        assert!(is_valid_pr_url(
            "https://gitlab.com/org/repo/-/merge_requests/456"
        ));
        assert!(is_valid_pr_url(
            "https://bitbucket.org/org/repo/pull-requests/789"
        ));
        assert!(!is_valid_pr_url("https://example.com"));
        assert!(!is_valid_pr_url("not a url"));
    }

    #[test]
    fn test_help_command() {
        let handler = SlashCommandHandler::new();
        let result = handler.handle_help().unwrap();

        assert!(result.text.is_some());
        assert!(result.text.unwrap().contains("/cortex"));
    }

    #[test]
    fn test_cortex_command_empty() {
        let handler = SlashCommandHandler::new();
        let payload = SlashCommandPayload {
            token: "".to_string(),
            team_id: "T123".to_string(),
            team_domain: "test".to_string(),
            channel_id: "C123".to_string(),
            channel_name: "general".to_string(),
            user_id: "U123".to_string(),
            user_name: "testuser".to_string(),
            command: "/cortex".to_string(),
            text: "".to_string(),
            response_url: "https://hooks.slack.com/...".to_string(),
            trigger_id: "123.456".to_string(),
            api_app_id: "A123".to_string(),
        };

        let result = handler.handle(&payload).unwrap();
        assert_eq!(result.response_type, Some(ResponseType::Ephemeral));
    }

    #[test]
    fn test_review_command_invalid_url() {
        let handler = SlashCommandHandler::new();
        let payload = SlashCommandPayload {
            token: "".to_string(),
            team_id: "T123".to_string(),
            team_domain: "test".to_string(),
            channel_id: "C123".to_string(),
            channel_name: "general".to_string(),
            user_id: "U123".to_string(),
            user_name: "testuser".to_string(),
            command: "/cortex-review".to_string(),
            text: "not a url".to_string(),
            response_url: "https://hooks.slack.com/...".to_string(),
            trigger_id: "123.456".to_string(),
            api_app_id: "A123".to_string(),
        };

        let result = handler.handle(&payload).unwrap();
        assert_eq!(result.response_type, Some(ResponseType::Ephemeral));
    }
}
