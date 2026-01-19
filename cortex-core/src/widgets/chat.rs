//! Chat message display widget with streaming support.
//!
//! Provides widgets for rendering chat conversations with support for
//! multiple message roles, streaming text with typewriter animation,
//! and basic markdown-lite rendering.
//!
//! ## Example
//!
//! ```rust,ignore
//! use cortex_engine::widgets::{ChatWidget, Message, MessageRole};
//! use cortex_engine::animation::Typewriter;
//!
//! let messages = vec![
//!     Message::user("Hello!"),
//!     Message::assistant("Hi there! How can I help?").streaming(),
//! ];
//!
//! let typewriter = Typewriter::new("Hi there! How can I help?".to_string(), 60.0);
//! let chat = ChatWidget::new(&messages)
//!     .typewriter(&typewriter)
//!     .show_timestamps(true);
//! ```

use crate::animation::Typewriter;
use crate::style::CortexStyle;
use ratatui::prelude::*;
use ratatui::widgets::Widget;

/// The cursor character displayed at the end of streaming text.
const STREAMING_CURSOR: &str = "▌";

// ============================================================
// MESSAGE ROLE
// ============================================================

/// Identifies the sender of a chat message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageRole {
    /// Message from the user
    User,
    /// Message from the AI assistant
    Assistant,
    /// System-level message (instructions, context)
    System,
    /// Output from a tool invocation
    Tool,
}

impl MessageRole {
    /// Returns the display prefix for this role.
    pub fn prefix(&self) -> &'static str {
        match self {
            MessageRole::User => "> ",
            MessageRole::Assistant => "",
            MessageRole::System => "System: ",
            MessageRole::Tool => "", // Tool messages use tool_name as prefix
        }
    }

    /// Returns the style for this role.
    pub fn style(&self) -> Style {
        match self {
            MessageRole::User => CortexStyle::user_message(),
            MessageRole::Assistant => CortexStyle::assistant_message(),
            MessageRole::System => CortexStyle::system_message(),
            MessageRole::Tool => CortexStyle::info(),
        }
    }
}

// ============================================================
// MESSAGE
// ============================================================

/// A single chat message with metadata.
#[derive(Debug, Clone)]
pub struct Message {
    /// The role of the message sender
    pub role: MessageRole,
    /// The message content
    pub content: String,
    /// Optional timestamp string
    pub timestamp: Option<String>,
    /// Whether this message is currently streaming
    pub is_streaming: bool,
    /// Tool name (for Tool role messages)
    pub tool_name: Option<String>,
}

impl Message {
    /// Creates a new user message.
    pub fn user(content: impl Into<String>) -> Self {
        Self {
            role: MessageRole::User,
            content: content.into(),
            timestamp: None,
            is_streaming: false,
            tool_name: None,
        }
    }

    /// Creates a new assistant message.
    pub fn assistant(content: impl Into<String>) -> Self {
        Self {
            role: MessageRole::Assistant,
            content: content.into(),
            timestamp: None,
            is_streaming: false,
            tool_name: None,
        }
    }

    /// Creates a new system message.
    pub fn system(content: impl Into<String>) -> Self {
        Self {
            role: MessageRole::System,
            content: content.into(),
            timestamp: None,
            is_streaming: false,
            tool_name: None,
        }
    }

    /// Creates a new tool output message.
    pub fn tool(name: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            role: MessageRole::Tool,
            content: content.into(),
            timestamp: None,
            is_streaming: false,
            tool_name: Some(name.into()),
        }
    }

    /// Marks this message as currently streaming.
    pub fn streaming(mut self) -> Self {
        self.is_streaming = true;
        self
    }

    /// Adds a timestamp to this message.
    pub fn with_timestamp(mut self, ts: impl Into<String>) -> Self {
        self.timestamp = Some(ts.into());
        self
    }

    /// Returns the display prefix for this message.
    fn prefix(&self) -> String {
        match self.role {
            MessageRole::Tool => {
                if let Some(ref name) = self.tool_name {
                    format!("[{}]: ", name)
                } else {
                    "[tool]: ".to_string()
                }
            }
            _ => self.role.prefix().to_string(),
        }
    }
}

// ============================================================
// STYLED SEGMENT
// ============================================================

/// A segment of text with associated styling.
#[derive(Debug, Clone)]
struct StyledSegment {
    text: String,
    style: Style,
}

// ============================================================
// MARKDOWN-LITE PARSER
// ============================================================

/// Parses text with basic markdown formatting.
///
/// Supports:
/// - Bold: **text** or __text__
/// - Code: `code`
fn parse_markdown_lite(text: &str, base_style: Style) -> Vec<StyledSegment> {
    let mut segments = Vec::new();
    let mut current_text = String::new();
    let mut chars = text.chars().peekable();

    while let Some(ch) = chars.next() {
        match ch {
            '*' if chars.peek() == Some(&'*') => {
                // Consume the second '*'
                chars.next();

                // Push current text if any
                if !current_text.is_empty() {
                    segments.push(StyledSegment {
                        text: std::mem::take(&mut current_text),
                        style: base_style,
                    });
                }

                // Collect bold text until **
                let mut bold_text = String::new();
                let mut found_end = false;
                while let Some(c) = chars.next() {
                    if c == '*' && chars.peek() == Some(&'*') {
                        chars.next(); // Consume second '*'
                        found_end = true;
                        break;
                    }
                    bold_text.push(c);
                }

                if found_end && !bold_text.is_empty() {
                    segments.push(StyledSegment {
                        text: bold_text,
                        style: base_style.add_modifier(Modifier::BOLD),
                    });
                } else {
                    // No closing **, treat as literal
                    current_text.push_str("**");
                    current_text.push_str(&bold_text);
                }
            }
            '_' if chars.peek() == Some(&'_') => {
                // Consume the second '_'
                chars.next();

                // Push current text if any
                if !current_text.is_empty() {
                    segments.push(StyledSegment {
                        text: std::mem::take(&mut current_text),
                        style: base_style,
                    });
                }

                // Collect bold text until __
                let mut bold_text = String::new();
                let mut found_end = false;
                while let Some(c) = chars.next() {
                    if c == '_' && chars.peek() == Some(&'_') {
                        chars.next(); // Consume second '_'
                        found_end = true;
                        break;
                    }
                    bold_text.push(c);
                }

                if found_end && !bold_text.is_empty() {
                    segments.push(StyledSegment {
                        text: bold_text,
                        style: base_style.add_modifier(Modifier::BOLD),
                    });
                } else {
                    // No closing __, treat as literal
                    current_text.push_str("__");
                    current_text.push_str(&bold_text);
                }
            }
            '`' => {
                // Push current text if any
                if !current_text.is_empty() {
                    segments.push(StyledSegment {
                        text: std::mem::take(&mut current_text),
                        style: base_style,
                    });
                }

                // Collect code text until `
                let mut code_text = String::new();
                let mut found_end = false;
                while let Some(c) = chars.next() {
                    if c == '`' {
                        found_end = true;
                        break;
                    }
                    code_text.push(c);
                }

                if found_end {
                    segments.push(StyledSegment {
                        text: code_text,
                        style: CortexStyle::code(),
                    });
                } else {
                    // No closing `, treat as literal
                    current_text.push('`');
                    current_text.push_str(&code_text);
                }
            }
            _ => {
                current_text.push(ch);
            }
        }
    }

    // Push remaining text
    if !current_text.is_empty() {
        segments.push(StyledSegment {
            text: current_text,
            style: base_style,
        });
    }

    // Return at least one empty segment if nothing was parsed
    if segments.is_empty() {
        segments.push(StyledSegment {
            text: String::new(),
            style: base_style,
        });
    }

    segments
}

// ============================================================
// TEXT WRAPPING
// ============================================================

/// Wraps text to fit within the specified width.
fn wrap_text(text: &str, max_width: usize) -> Vec<String> {
    if max_width == 0 {
        return vec![text.to_string()];
    }

    let mut lines = Vec::new();
    for line in text.lines() {
        if line.is_empty() {
            lines.push(String::new());
            continue;
        }

        let mut current_line = String::new();
        let mut current_width = 0;

        for word in line.split_whitespace() {
            let word_width = word.chars().count();

            if current_width == 0 {
                // First word on the line
                if word_width > max_width {
                    // Word is longer than max width, split it
                    let mut remaining = word;
                    while !remaining.is_empty() {
                        let (chunk, rest) = split_at_char_boundary(remaining, max_width);
                        lines.push(chunk.to_string());
                        remaining = rest;
                    }
                } else {
                    current_line = word.to_string();
                    current_width = word_width;
                }
            } else if current_width + 1 + word_width <= max_width {
                // Word fits on current line
                current_line.push(' ');
                current_line.push_str(word);
                current_width += 1 + word_width;
            } else {
                // Word doesn't fit, start new line
                lines.push(std::mem::take(&mut current_line));
                if word_width > max_width {
                    // Word is longer than max width, split it
                    let mut remaining = word;
                    while !remaining.is_empty() {
                        let (chunk, rest) = split_at_char_boundary(remaining, max_width);
                        if rest.is_empty() {
                            current_line = chunk.to_string();
                            current_width = chunk.chars().count();
                        } else {
                            lines.push(chunk.to_string());
                        }
                        remaining = rest;
                    }
                } else {
                    current_line = word.to_string();
                    current_width = word_width;
                }
            }
        }

        if !current_line.is_empty() {
            lines.push(current_line);
        }
    }

    if lines.is_empty() {
        lines.push(String::new());
    }

    lines
}

/// Splits a string at a character boundary, returning (prefix, suffix).
fn split_at_char_boundary(s: &str, max_chars: usize) -> (&str, &str) {
    if max_chars == 0 {
        return ("", s);
    }

    let mut char_count = 0;
    let mut byte_idx = 0;

    for (idx, _) in s.char_indices() {
        if char_count >= max_chars {
            byte_idx = idx;
            break;
        }
        char_count += 1;
        byte_idx = s.len();
    }

    s.split_at(byte_idx)
}

// ============================================================
// MESSAGE CELL WIDGET
// ============================================================

/// Widget for rendering a single chat message.
///
/// Handles text wrapping, markdown-lite formatting, and streaming animation.
pub struct MessageCell<'a> {
    message: &'a Message,
    typewriter: Option<&'a Typewriter>,
    show_role_prefix: bool,
    max_width: Option<u16>,
}

impl<'a> MessageCell<'a> {
    /// Creates a new message cell for the given message.
    pub fn new(message: &'a Message) -> Self {
        Self {
            message,
            typewriter: None,
            show_role_prefix: true,
            max_width: None,
        }
    }

    /// Sets the typewriter for streaming animation.
    ///
    /// When provided and the message is streaming, the visible text
    /// will be determined by the typewriter's progress.
    pub fn typewriter(mut self, typewriter: &'a Typewriter) -> Self {
        self.typewriter = Some(typewriter);
        self
    }

    /// Sets whether to show the role prefix (e.g., "You: ", "Assistant: ").
    pub fn show_role_prefix(mut self, show: bool) -> Self {
        self.show_role_prefix = show;
        self
    }

    /// Sets the maximum width for text wrapping.
    pub fn max_width(mut self, width: u16) -> Self {
        self.max_width = Some(width);
        self
    }

    /// Calculates the height needed to render this message.
    pub fn required_height(&self, width: u16) -> u16 {
        let content = self.get_display_content();
        let prefix_len = if self.show_role_prefix {
            self.message.prefix().chars().count()
        } else {
            0
        };

        let effective_width = self.max_width.unwrap_or(width) as usize;
        if effective_width == 0 {
            return 1;
        }

        // Account for prefix on first line
        let first_line_width = effective_width.saturating_sub(prefix_len);
        let wrapped = wrap_text(&content, first_line_width.max(1));

        // If content is short enough to fit with prefix, just count lines
        let lines = wrapped.len();
        lines.max(1) as u16
    }

    /// Gets the content to display, accounting for streaming.
    fn get_display_content(&self) -> String {
        if self.message.is_streaming {
            if let Some(tw) = self.typewriter {
                tw.visible_text().to_string()
            } else {
                self.message.content.clone()
            }
        } else {
            self.message.content.clone()
        }
    }
}

impl<'a> Widget for MessageCell<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.width == 0 || area.height == 0 {
            return;
        }

        let style = self.message.role.style();
        let content = self.get_display_content();
        let effective_width = self.max_width.unwrap_or(area.width) as usize;

        // Render prefix on first line
        let prefix = if self.show_role_prefix {
            self.message.prefix()
        } else {
            String::new()
        };
        let prefix_len = prefix.chars().count();

        let mut y = area.y;
        let mut x = area.x;

        // Render the prefix with the role's style
        if !prefix.is_empty() {
            for ch in prefix.chars() {
                if x >= area.x + area.width {
                    break;
                }
                if let Some(cell) = buf.cell_mut((x, y)) {
                    cell.set_char(ch).set_style(style);
                }
                x += 1;
            }
        }

        // Calculate remaining width for content on first line
        let first_line_width = effective_width.saturating_sub(prefix_len);

        // Parse and render content with markdown-lite
        let segments = parse_markdown_lite(&content, style);

        // Flatten segments into chars with styles for easier line wrapping
        let styled_chars: Vec<(char, Style)> = segments
            .iter()
            .flat_map(|seg| seg.text.chars().map(move |c| (c, seg.style)))
            .collect();

        let mut char_idx = 0;
        let total_chars = styled_chars.len();

        // Render first line (after prefix)
        let mut remaining_width = if first_line_width > 0 {
            first_line_width
        } else {
            effective_width
        };

        while char_idx < total_chars && y < area.y + area.height {
            let (ch, char_style) = styled_chars[char_idx];

            if ch == '\n' {
                // Move to next line
                y += 1;
                x = area.x;
                remaining_width = effective_width;
                char_idx += 1;
                continue;
            }

            if remaining_width == 0 {
                // Move to next line
                y += 1;
                x = area.x;
                remaining_width = effective_width;
                if y >= area.y + area.height {
                    break;
                }
            }

            if x < area.x + area.width {
                if let Some(cell) = buf.cell_mut((x, y)) {
                    cell.set_char(ch).set_style(char_style);
                }
                x += 1;
                remaining_width = remaining_width.saturating_sub(1);
            }
            char_idx += 1;
        }

        // Add streaming cursor if applicable
        if self.message.is_streaming {
            let show_cursor = if let Some(tw) = self.typewriter {
                !tw.is_complete()
            } else {
                true
            };

            if show_cursor && x < area.x + area.width && y < area.y + area.height {
                if let Some(cell) = buf.cell_mut((x, y)) {
                    cell.set_char(STREAMING_CURSOR.chars().next().unwrap())
                        .set_style(style);
                }
            }
        }

        // Render timestamp if present and there's room
        if let Some(ref ts) = self.message.timestamp {
            let ts_style = CortexStyle::dimmed();
            let ts_len = ts.chars().count();

            // Place timestamp at the end of the last content line
            if y < area.y + area.height {
                let ts_x = area.x + area.width - ts_len as u16 - 1;
                if ts_x > x + 2 {
                    // Ensure some gap
                    let mut tx = ts_x;
                    for ch in ts.chars() {
                        if tx < area.x + area.width {
                            if let Some(cell) = buf.cell_mut((tx, y)) {
                                cell.set_char(ch).set_style(ts_style);
                            }
                            tx += 1;
                        }
                    }
                }
            }
        }
    }
}

// ============================================================
// CHAT WIDGET
// ============================================================

/// Widget for rendering a list of chat messages.
///
/// Supports scrolling, streaming animation, and text selection.
pub struct ChatWidget<'a> {
    messages: &'a [Message],
    scroll_offset: usize,
    typewriter: Option<&'a Typewriter>,
    show_timestamps: bool,
    /// Selection bounds: ((start_col, start_row), (end_col, end_row)) relative to chat area
    selection: Option<((u16, u16), (u16, u16))>,
}

impl<'a> ChatWidget<'a> {
    /// Creates a new chat widget with the given messages.
    pub fn new(messages: &'a [Message]) -> Self {
        Self {
            messages,
            scroll_offset: 0,
            typewriter: None,
            show_timestamps: false,
            selection: None,
        }
    }

    /// Sets the scroll offset (number of messages to skip from the top).
    pub fn scroll_offset(mut self, offset: usize) -> Self {
        self.scroll_offset = offset;
        self
    }

    /// Sets the typewriter for streaming animation.
    ///
    /// The typewriter will be applied to the last message if it's streaming.
    pub fn typewriter(mut self, typewriter: &'a Typewriter) -> Self {
        self.typewriter = Some(typewriter);
        self
    }

    /// Sets whether to show timestamps on messages.
    pub fn show_timestamps(mut self, show: bool) -> Self {
        self.show_timestamps = show;
        self
    }

    /// Sets the text selection bounds for highlighting.
    ///
    /// The bounds are in chat-area-relative coordinates.
    /// Start should be before end in reading order.
    pub fn with_selection(mut self, selection: ((u16, u16), (u16, u16))) -> Self {
        self.selection = Some(selection);
        self
    }

    /// Clears the text selection.
    pub fn clear_selection(mut self) -> Self {
        self.selection = None;
        self
    }

    /// Calculates the total height needed to render all messages.
    pub fn total_height(&self, width: u16) -> u16 {
        self.messages
            .iter()
            .map(|msg| {
                let cell = MessageCell::new(msg);
                cell.required_height(width) + 1 // +1 for spacing between messages
            })
            .sum::<u16>()
            .saturating_sub(1) // Remove trailing space
    }

    /// Returns the number of messages.
    pub fn message_count(&self) -> usize {
        self.messages.len()
    }
}

impl<'a> Widget for ChatWidget<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.width == 0 || area.height == 0 || self.messages.is_empty() {
            return;
        }

        let mut y = area.y;
        let message_count = self.messages.len();

        // Skip messages based on scroll offset
        for (idx, message) in self.messages.iter().enumerate().skip(self.scroll_offset) {
            if y >= area.y + area.height {
                break;
            }

            // Determine if this message should use the typewriter
            let is_last = idx == message_count - 1;
            let use_typewriter = is_last && message.is_streaming && self.typewriter.is_some();

            let mut cell = MessageCell::new(message).max_width(area.width);

            if use_typewriter {
                if let Some(tw) = self.typewriter {
                    cell = cell.typewriter(tw);
                }
            }

            // Calculate message height
            let msg_height = cell.required_height(area.width);
            let available_height = area.y + area.height - y;

            // Render the message
            let msg_area = Rect {
                x: area.x,
                y,
                width: area.width,
                height: msg_height.min(available_height),
            };

            cell.render(msg_area, buf);

            // Move to next message position (with spacing)
            y += msg_height + 1;
        }

        // Apply selection highlight if present
        if let Some(((start_col, start_row), (end_col, end_row))) = self.selection {
            apply_selection_highlight(buf, area, start_col, start_row, end_col, end_row);
        }
    }
}

/// Extracts text from the rendered chat area based on selection bounds.
///
/// This function reconstructs the text that would be visible in the selection
/// by examining the buffer contents.
pub fn extract_selected_text(
    buf: &Buffer,
    area: Rect,
    start_col: u16,
    start_row: u16,
    end_col: u16,
    end_row: u16,
) -> String {
    let mut result = String::new();

    for row in start_row..=end_row {
        let screen_y = area.y + row;
        if screen_y >= area.y + area.height {
            break;
        }

        // Determine column range for this row
        let col_start = if row == start_row { start_col } else { 0 };
        let col_end = if row == end_row {
            end_col
        } else {
            area.width.saturating_sub(1)
        };

        let mut line = String::new();
        for col in col_start..=col_end {
            let screen_x = area.x + col;
            if screen_x >= area.x + area.width {
                break;
            }

            if let Some(cell) = buf.cell((screen_x, screen_y)) {
                line.push_str(cell.symbol());
            }
        }

        // Trim trailing whitespace from each line
        let trimmed = line.trim_end();
        result.push_str(trimmed);

        // Add newline between rows (except for last row)
        if row < end_row {
            result.push('\n');
        }
    }

    result
}

/// Applies selection highlight to the buffer.
///
/// Inverts the colors of selected text to show selection.
fn apply_selection_highlight(
    buf: &mut Buffer,
    area: Rect,
    start_col: u16,
    start_row: u16,
    end_col: u16,
    end_row: u16,
) {
    // Selection highlight style (inverted colors)
    let selection_bg = Color::Rgb(60, 100, 140); // Blue-ish highlight

    for row in start_row..=end_row {
        let screen_y = area.y + row;
        if screen_y >= area.y + area.height {
            break;
        }

        // Determine column range for this row
        let col_start = if row == start_row { start_col } else { 0 };
        let col_end = if row == end_row {
            end_col
        } else {
            area.width.saturating_sub(1)
        };

        for col in col_start..=col_end {
            let screen_x = area.x + col;
            if screen_x >= area.x + area.width {
                break;
            }

            if let Some(cell) = buf.cell_mut((screen_x, screen_y)) {
                // Apply selection background
                cell.set_bg(selection_bg);
            }
        }
    }
}

// ============================================================
// TESTS
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_message_role_prefix() {
        assert_eq!(MessageRole::User.prefix(), "You: ");
        assert_eq!(MessageRole::Assistant.prefix(), "Assistant: ");
        assert_eq!(MessageRole::System.prefix(), "System: ");
        assert_eq!(MessageRole::Tool.prefix(), "");
    }

    #[test]
    fn test_message_creation() {
        let user_msg = Message::user("Hello");
        assert_eq!(user_msg.role, MessageRole::User);
        assert_eq!(user_msg.content, "Hello");
        assert!(!user_msg.is_streaming);

        let assistant_msg = Message::assistant("Hi there");
        assert_eq!(assistant_msg.role, MessageRole::Assistant);

        let system_msg = Message::system("Context");
        assert_eq!(system_msg.role, MessageRole::System);

        let tool_msg = Message::tool("search", "Results...");
        assert_eq!(tool_msg.role, MessageRole::Tool);
        assert_eq!(tool_msg.tool_name, Some("search".to_string()));
    }

    #[test]
    fn test_message_streaming() {
        let msg = Message::assistant("Hi").streaming();
        assert!(msg.is_streaming);
    }

    #[test]
    fn test_message_timestamp() {
        let msg = Message::user("Hi").with_timestamp("12:00");
        assert_eq!(msg.timestamp, Some("12:00".to_string()));
    }

    #[test]
    fn test_tool_message_prefix() {
        let msg = Message::tool("search", "Results");
        assert_eq!(msg.prefix(), "[search]: ");

        let mut msg_no_name = Message::tool("", "Results");
        msg_no_name.tool_name = None;
        assert_eq!(msg_no_name.prefix(), "[tool]: ");
    }

    #[test]
    fn test_wrap_text_simple() {
        let text = "Hello world";
        let wrapped = wrap_text(text, 20);
        assert_eq!(wrapped, vec!["Hello world"]);
    }

    #[test]
    fn test_wrap_text_multiple_lines() {
        let text = "Hello world this is a test";
        let wrapped = wrap_text(text, 12);
        assert_eq!(wrapped.len(), 3);
        assert_eq!(wrapped[0], "Hello world");
        assert_eq!(wrapped[1], "this is a");
        assert_eq!(wrapped[2], "test");
    }

    #[test]
    fn test_wrap_text_long_word() {
        let text = "supercalifragilisticexpialidocious";
        let wrapped = wrap_text(text, 10);
        assert!(wrapped.len() > 1);
        for line in &wrapped {
            assert!(line.chars().count() <= 10);
        }
    }

    #[test]
    fn test_wrap_text_empty() {
        let text = "";
        let wrapped = wrap_text(text, 10);
        assert_eq!(wrapped, vec![""]);
    }

    #[test]
    fn test_wrap_text_newlines() {
        let text = "Line 1\nLine 2\nLine 3";
        let wrapped = wrap_text(text, 20);
        assert_eq!(wrapped.len(), 3);
        assert_eq!(wrapped[0], "Line 1");
        assert_eq!(wrapped[1], "Line 2");
        assert_eq!(wrapped[2], "Line 3");
    }

    #[test]
    fn test_parse_markdown_lite_plain() {
        let segments = parse_markdown_lite("Hello world", Style::default());
        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].text, "Hello world");
    }

    #[test]
    fn test_parse_markdown_lite_bold() {
        let segments = parse_markdown_lite("Hello **bold** world", Style::default());
        assert_eq!(segments.len(), 3);
        assert_eq!(segments[0].text, "Hello ");
        assert_eq!(segments[1].text, "bold");
        assert!(segments[1].style.add_modifier == Modifier::BOLD.into());
        assert_eq!(segments[2].text, " world");
    }

    #[test]
    fn test_parse_markdown_lite_code() {
        let segments = parse_markdown_lite("Use `code` here", Style::default());
        assert_eq!(segments.len(), 3);
        assert_eq!(segments[0].text, "Use ");
        assert_eq!(segments[1].text, "code");
        assert_eq!(segments[2].text, " here");
    }

    #[test]
    fn test_parse_markdown_lite_unclosed() {
        let segments = parse_markdown_lite("Hello **unclosed", Style::default());
        // Should treat ** as literal - may create multiple segments with same style
        assert_eq!(segments.len(), 2);
        assert_eq!(segments[0].text, "Hello ");
        assert_eq!(segments[1].text, "**unclosed");
    }

    #[test]
    fn test_split_at_char_boundary() {
        let (a, b) = split_at_char_boundary("hello", 3);
        assert_eq!(a, "hel");
        assert_eq!(b, "lo");

        let (a, b) = split_at_char_boundary("hello", 10);
        assert_eq!(a, "hello");
        assert_eq!(b, "");

        let (a, b) = split_at_char_boundary("日本語", 2);
        assert_eq!(a, "日本");
        assert_eq!(b, "語");
    }

    #[test]
    fn test_chat_widget_creation() {
        let messages = vec![Message::user("Hello"), Message::assistant("Hi there")];
        let widget = ChatWidget::new(&messages);
        assert_eq!(widget.message_count(), 2);
    }

    #[test]
    fn test_message_cell_height() {
        let msg = Message::user("Hello");
        let cell = MessageCell::new(&msg);
        let height = cell.required_height(80);
        assert!(height >= 1);
    }

    #[test]
    fn test_message_cell_height_long_message() {
        let long_content = "This is a very long message that should wrap across multiple lines when rendered in a narrow terminal window.";
        let msg = Message::user(long_content);
        let cell = MessageCell::new(&msg);
        let height = cell.required_height(20);
        assert!(height > 1);
    }
}
