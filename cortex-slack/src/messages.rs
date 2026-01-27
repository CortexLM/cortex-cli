//! Message formatting for Slack.
//!
//! Provides utilities for converting Markdown to Slack's mrkdwn format
//! and building rich Block Kit messages.

use crate::types::*;

/// Convert standard Markdown to Slack mrkdwn format.
///
/// Slack uses a different syntax:
/// - `**bold**` -> `*bold*`
/// - `__italic__` -> `_italic_`
/// - `~~strike~~` -> `~strike~`
/// - Code blocks remain the same
///
/// # Example
/// ```
/// use cortex_slack::markdown_to_mrkdwn;
///
/// let md = "**bold** and __italic__";
/// let mrkdwn = markdown_to_mrkdwn(md);
/// assert_eq!(mrkdwn, "*bold* and _italic_");
/// ```
pub fn markdown_to_mrkdwn(md: &str) -> String {
    let mut result = String::with_capacity(md.len());
    let mut chars = md.chars().peekable();
    let mut in_code_block = false;
    let mut in_inline_code = false;

    while let Some(c) = chars.next() {
        // Track code blocks (don't transform inside them)
        if c == '`' {
            if chars.peek() == Some(&'`') && chars.clone().nth(1) == Some('`') {
                // Triple backtick - code block
                result.push_str("```");
                chars.next();
                chars.next();
                in_code_block = !in_code_block;
                continue;
            } else if !in_code_block {
                // Single backtick - inline code
                result.push(c);
                in_inline_code = !in_inline_code;
                continue;
            }
        }

        // Don't transform inside code
        if in_code_block || in_inline_code {
            result.push(c);
            continue;
        }

        // Transform Markdown to mrkdwn
        match c {
            '*' if chars.peek() == Some(&'*') => {
                // **bold** -> *bold*
                chars.next();
                result.push('*');
            }
            '_' if chars.peek() == Some(&'_') => {
                // __italic__ -> _italic_
                chars.next();
                result.push('_');
            }
            '~' if chars.peek() == Some(&'~') => {
                // ~~strike~~ -> ~strike~
                chars.next();
                result.push('~');
            }
            _ => result.push(c),
        }
    }

    result
}

/// A Slack message with optional blocks.
#[derive(Debug, Clone)]
pub struct SlackMessage {
    /// Plain text content (also used as fallback).
    pub text: String,
    /// Block Kit blocks.
    pub blocks: Option<Vec<Block>>,
    /// Thread timestamp (for replies).
    pub thread_ts: Option<String>,
    /// Whether to unfurl links.
    pub unfurl_links: bool,
    /// Whether to unfurl media.
    pub unfurl_media: bool,
}

impl SlackMessage {
    /// Create a simple text message.
    pub fn text(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            blocks: None,
            thread_ts: None,
            unfurl_links: true,
            unfurl_media: true,
        }
    }

    /// Create a message with blocks.
    pub fn with_blocks(text: impl Into<String>, blocks: Vec<Block>) -> Self {
        Self {
            text: text.into(),
            blocks: Some(blocks),
            thread_ts: None,
            unfurl_links: true,
            unfurl_media: true,
        }
    }

    /// Set as a thread reply.
    pub fn in_thread(mut self, thread_ts: impl Into<String>) -> Self {
        self.thread_ts = Some(thread_ts.into());
        self
    }

    /// Disable link unfurling.
    pub fn no_unfurl_links(mut self) -> Self {
        self.unfurl_links = false;
        self
    }
}

/// Builder for constructing Slack messages with Block Kit.
pub struct SlackMessageBuilder {
    blocks: Vec<Block>,
    fallback_text: String,
}

impl SlackMessageBuilder {
    /// Create a new message builder.
    pub fn new() -> Self {
        Self {
            blocks: Vec::new(),
            fallback_text: String::new(),
        }
    }

    /// Add a header block.
    pub fn header(mut self, text: impl Into<String>) -> Self {
        let text_str = text.into();
        self.blocks.push(Block::Header(HeaderBlock {
            text: TextObject::plain_text(&text_str),
            block_id: None,
        }));
        self
    }

    /// Add a section with mrkdwn text.
    pub fn section(mut self, text: impl Into<String>) -> Self {
        let text_str = text.into();
        if self.fallback_text.is_empty() {
            self.fallback_text = text_str.clone();
        }
        self.blocks.push(Block::Section(SectionBlock {
            text: Some(TextObject::mrkdwn(text_str)),
            block_id: None,
            fields: None,
            accessory: None,
        }));
        self
    }

    /// Add a section with plain text.
    pub fn section_plain(mut self, text: impl Into<String>) -> Self {
        let text_str = text.into();
        if self.fallback_text.is_empty() {
            self.fallback_text = text_str.clone();
        }
        self.blocks.push(Block::Section(SectionBlock {
            text: Some(TextObject::plain_text(text_str)),
            block_id: None,
            fields: None,
            accessory: None,
        }));
        self
    }

    /// Add a section with fields (for multi-column layout).
    pub fn section_fields(mut self, fields: Vec<(String, String)>) -> Self {
        let field_objects: Vec<TextObject> = fields
            .into_iter()
            .flat_map(|(label, value)| {
                vec![
                    TextObject::mrkdwn(format!("*{}*", label)),
                    TextObject::mrkdwn(value),
                ]
            })
            .collect();

        self.blocks.push(Block::Section(SectionBlock {
            text: None,
            block_id: None,
            fields: Some(field_objects),
            accessory: None,
        }));
        self
    }

    /// Add a divider.
    pub fn divider(mut self) -> Self {
        self.blocks
            .push(Block::Divider(DividerBlock { block_id: None }));
        self
    }

    /// Add a context block with text.
    pub fn context(mut self, text: impl Into<String>) -> Self {
        self.blocks.push(Block::Context(ContextBlock {
            elements: vec![ContextElement::Mrkdwn { text: text.into() }],
            block_id: None,
        }));
        self
    }

    /// Add multiple context elements.
    pub fn context_elements(mut self, elements: Vec<String>) -> Self {
        let ctx_elements: Vec<ContextElement> = elements
            .into_iter()
            .map(|text| ContextElement::Mrkdwn { text })
            .collect();

        self.blocks.push(Block::Context(ContextBlock {
            elements: ctx_elements,
            block_id: None,
        }));
        self
    }

    /// Set fallback text.
    pub fn fallback(mut self, text: impl Into<String>) -> Self {
        self.fallback_text = text.into();
        self
    }

    /// Build the message.
    pub fn build(self) -> SlackMessage {
        let fallback = if self.fallback_text.is_empty() {
            "Message from Cortex".to_string()
        } else {
            self.fallback_text
        };

        SlackMessage::with_blocks(fallback, self.blocks)
    }
}

impl Default for SlackMessageBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// Format a response from an agent/AI for Slack display.
pub fn format_response(content: &str, tool_count: usize, token_count: u32) -> SlackMessage {
    let mut builder = SlackMessageBuilder::new()
        .header("🤖 Cortex Response")
        .section(markdown_to_mrkdwn(content));

    // Add metadata if present
    let mut context_items = Vec::new();

    if tool_count > 0 {
        context_items.push(format!(
            "🔧 Used {} tool{}",
            tool_count,
            if tool_count == 1 { "" } else { "s" }
        ));
    }

    if token_count > 0 {
        context_items.push(format!("📊 {} tokens", token_count));
    }

    if !context_items.is_empty() {
        builder = builder.divider().context_elements(context_items);
    }

    builder.build()
}

/// Format an error message for Slack.
pub fn format_error(error: &str) -> SlackMessage {
    SlackMessageBuilder::new()
        .section(format!("❌ *Error*: {}", error))
        .build()
}

/// Format a "processing" indicator.
pub fn format_processing() -> SlackMessage {
    SlackMessage::text("🔄 Processing your request...")
}

/// Format a code review result for Slack.
pub fn format_code_review(
    pr_url: &str,
    summary: &str,
    issues: &[(String, String)],
    suggestions: &[String],
) -> SlackMessage {
    let mut builder = SlackMessageBuilder::new()
        .header("📝 Code Review")
        .section(format!("<{}|View PR>", pr_url))
        .divider()
        .section(markdown_to_mrkdwn(summary));

    // Add issues if any
    if !issues.is_empty() {
        builder = builder.divider().section("*Issues Found:*");
        for (file, issue) in issues {
            builder = builder.context(format!("• `{}`: {}", file, issue));
        }
    }

    // Add suggestions if any
    if !suggestions.is_empty() {
        builder = builder.divider().section("*Suggestions:*");
        for suggestion in suggestions {
            builder = builder.context(format!("• {}", suggestion));
        }
    }

    builder.build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_markdown_to_mrkdwn_bold() {
        assert_eq!(markdown_to_mrkdwn("**bold**"), "*bold*");
        assert_eq!(markdown_to_mrkdwn("some **bold** text"), "some *bold* text");
    }

    #[test]
    fn test_markdown_to_mrkdwn_italic() {
        assert_eq!(markdown_to_mrkdwn("__italic__"), "_italic_");
        assert_eq!(
            markdown_to_mrkdwn("some __italic__ text"),
            "some _italic_ text"
        );
    }

    #[test]
    fn test_markdown_to_mrkdwn_strike() {
        assert_eq!(markdown_to_mrkdwn("~~strike~~"), "~strike~");
    }

    #[test]
    fn test_markdown_to_mrkdwn_code_preserved() {
        // Code blocks should not be transformed
        assert_eq!(
            markdown_to_mrkdwn("```**not bold**```"),
            "```**not bold**```"
        );
        assert_eq!(markdown_to_mrkdwn("`**inline**`"), "`**inline**`");
    }

    #[test]
    fn test_markdown_to_mrkdwn_mixed() {
        assert_eq!(
            markdown_to_mrkdwn("**bold** and __italic__ and ~~strike~~"),
            "*bold* and _italic_ and ~strike~"
        );
    }

    #[test]
    fn test_message_builder() {
        let msg = SlackMessageBuilder::new()
            .header("Test Header")
            .section("Test content")
            .divider()
            .context("Footer text")
            .build();

        assert!(msg.blocks.is_some());
        assert_eq!(msg.blocks.as_ref().unwrap().len(), 4);
    }

    #[test]
    fn test_format_response() {
        let msg = format_response("Hello **world**", 2, 100);
        assert!(!msg.text.is_empty());
        assert!(msg.blocks.is_some());
    }

    #[test]
    fn test_format_error() {
        let msg = format_error("Something went wrong");
        assert!(msg.text.contains("Error"));
    }

    #[test]
    fn test_slack_message_in_thread() {
        let msg = SlackMessage::text("Reply").in_thread("1234567890.123456");
        assert_eq!(msg.thread_ts, Some("1234567890.123456".to_string()));
    }
}
