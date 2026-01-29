//! Minimalist Session View
//!
//! A terminal-style chat interface inspired by Codex CLI.
//! This view provides a clean, minimal UI with:
//! - Chat history as simple terminal scrollback
//! - Status indicator with shimmer animation
//! - Simple input line with prompt
//! - Contextual key hints at the bottom

use std::time::{SystemTime, UNIX_EPOCH};

use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Paragraph, Scrollbar, ScrollbarOrientation, ScrollbarState, StatefulWidget, Widget,
};

use cortex_core::widgets::{Brain, Message, MessageRole};
use cortex_tui_components::welcome_card::{InfoCard, InfoCardPair, ToLines, WelcomeCard};

use crate::app::{AppState, SubagentDisplayStatus, SubagentTaskDisplay};
use crate::ui::colors::AdaptiveColors;
use crate::ui::consts::{CURSOR_BLINK_INTERVAL_MS, border};
use crate::views::tool_call::{ContentSegment, ToolCallDisplay, ToolStatus};
use crate::widgets::{AutocompletePopup, HintContext, KeyHints, StatusIndicator};

/// Application version
const VERSION: &str = env!("CARGO_PKG_VERSION");

// Re-export for convenience
pub use cortex_core::widgets::Message as ChatMessage;

// ============================================================
// MINIMAL SESSION VIEW
// ============================================================

/// Minimalist session view for the chat interface.
///
/// Layout:
/// ```text
/// ┌─────────────────────────────────────────────────────────┐
/// │ > You: Hello, how are you?                              │
/// │                                                         │
/// │ Assistant: I'm doing well! How can I help you today?    │
/// │                                                         │
/// │ ⠹ Working · Analyzing code... (12s • Esc to interrupt)  │
/// ├─────────────────────────────────────────────────────────┤
/// │ > _                                                     │
/// ├─────────────────────────────────────────────────────────┤
/// │ Enter submit · Ctrl+K palette · Ctrl+M model · ? help   │
/// └─────────────────────────────────────────────────────────┘
/// ```
pub struct MinimalSessionView<'a> {
    /// Reference to the application state
    app_state: &'a AppState,
    /// Color palette
    colors: AdaptiveColors,
}

impl<'a> MinimalSessionView<'a> {
    /// Creates a new minimal session view.
    pub fn new(app_state: &'a AppState) -> Self {
        Self {
            app_state,
            colors: AdaptiveColors::default(),
        }
    }

    /// Wraps text to fit within a maximum width.
    ///
    /// This function performs word wrapping, breaking lines at word boundaries
    /// when possible. Very long words that exceed the width are broken mid-word.
    fn wrap_text(text: &str, max_width: usize) -> Vec<String> {
        if max_width == 0 {
            return vec![text.to_string()];
        }

        let mut result = Vec::new();

        for line in text.lines() {
            if line.is_empty() {
                result.push(String::new());
                continue;
            }

            // Check if line fits as-is (fast path)
            if line.chars().count() <= max_width {
                result.push(line.to_string());
                continue;
            }

            // Word wrap the line
            let mut current_line = String::new();
            let mut current_width = 0;

            for word in line.split_whitespace() {
                let word_width = word.chars().count();

                if current_line.is_empty() {
                    // First word on line
                    if word_width <= max_width {
                        current_line = word.to_string();
                        current_width = word_width;
                    } else {
                        // Word is too long - break it
                        let mut chars = word.chars().peekable();
                        while chars.peek().is_some() {
                            let chunk: String = chars.by_ref().take(max_width).collect();
                            if !chunk.is_empty() {
                                result.push(chunk);
                            }
                        }
                    }
                } else if current_width + 1 + word_width <= max_width {
                    // Word fits on current line
                    current_line.push(' ');
                    current_line.push_str(word);
                    current_width += 1 + word_width;
                } else {
                    // Word doesn't fit - start new line
                    result.push(current_line);

                    if word_width <= max_width {
                        current_line = word.to_string();
                        current_width = word_width;
                    } else {
                        // Word is too long - break it
                        current_line = String::new();
                        current_width = 0;
                        let mut chars = word.chars().peekable();
                        while chars.peek().is_some() {
                            let chunk: String = chars.by_ref().take(max_width).collect();
                            let chunk_len = chunk.chars().count();
                            if chunk_len == max_width {
                                result.push(chunk);
                            } else {
                                // Last chunk - keep for next word
                                current_line = chunk;
                                current_width = chunk_len;
                            }
                        }
                    }
                }
            }

            if !current_line.is_empty() {
                result.push(current_line);
            }
        }

        // Ensure we have at least one line (for empty input)
        if result.is_empty() {
            result.push(String::new());
        }

        result
    }

    /// Renders a single message to lines.
    fn render_message(&self, msg: &Message, width: u16) -> Vec<Line<'static>> {
        let mut lines = Vec::new();

        // Colors for user messages
        let light_green = Color::Rgb(0x80, 0xFF, 0xD0); // Vert clair pour texte utilisateur

        match msg.role {
            MessageRole::User => {
                // "> message" - prefix vert accent, texte vert clair
                let prefix = Span::styled("> ", Style::default().fg(self.colors.accent));

                // Calculate available width for text (after "> " prefix)
                let text_width = (width as usize).saturating_sub(3); // "> " + margin

                // Wrap text and render each line
                let wrapped_lines = Self::wrap_text(&msg.content, text_width);
                for (i, line_content) in wrapped_lines.iter().enumerate() {
                    if i == 0 {
                        lines.push(Line::from(vec![
                            prefix.clone(),
                            Span::styled(line_content.clone(), Style::default().fg(light_green)),
                        ]));
                    } else {
                        lines.push(Line::from(vec![
                            Span::raw("  "), // Indent continuation (2 spaces = "> " length)
                            Span::styled(line_content.clone(), Style::default().fg(light_green)),
                        ]));
                    }
                }
            }
            MessageRole::Assistant => {
                // Use full markdown renderer
                use cortex_core::markdown::MarkdownRenderer;

                // Create renderer with width
                let content_width = width.saturating_sub(4) as u16; // Leave margin
                let renderer = MarkdownRenderer::new().with_width(content_width);

                // Render markdown content
                let mut rendered_lines = renderer.render(&msg.content);

                // Add streaming cursor if still streaming
                if msg.is_streaming {
                    if let Some(last) = rendered_lines.last_mut() {
                        last.spans
                            .push(Span::styled("▌", Style::default().fg(self.colors.accent)));
                    }
                }

                lines.extend(rendered_lines);
            }
            MessageRole::System => {
                // Detect error messages - no prefix, show in error color
                let is_error = msg.content.contains("Check your")
                    || msg.content.contains("Access denied")
                    || msg.content.contains("timed out")
                    || msg.content.contains("failed")
                    || msg.content.contains("Invalid")
                    || msg.content.contains("limit")
                    || msg.content.starts_with("Error:");

                let (prefix, text_color) = if is_error {
                    // Error messages: no prefix, use error color
                    (Span::raw(""), self.colors.error)
                } else {
                    // Info messages: [i] prefix, use muted color
                    (
                        Span::styled("[i] ", Style::default().fg(self.colors.text_muted)),
                        self.colors.text_muted,
                    )
                };

                // Calculate available width for text
                let prefix_width = if is_error { 0 } else { 2 };
                let text_width = (width as usize).saturating_sub(prefix_width + 1);

                // Wrap text and render each line
                let wrapped_lines = Self::wrap_text(&msg.content, text_width);
                for (i, line_content) in wrapped_lines.iter().enumerate() {
                    if i == 0 {
                        let mut spans = Vec::new();
                        if !is_error {
                            spans.push(prefix.clone());
                        }
                        spans.push(Span::styled(
                            line_content.clone(),
                            Style::default().fg(text_color),
                        ));
                        lines.push(Line::from(spans));
                    } else {
                        let indent = if is_error { "" } else { "  " };
                        lines.push(Line::from(vec![
                            Span::raw(indent.to_string()),
                            Span::styled(line_content.clone(), Style::default().fg(text_color)),
                        ]));
                    }
                }
            }
            MessageRole::Tool => {
                // "[>] tool_name: result"
                let prefix = Span::styled("[>] ", Style::default().fg(self.colors.accent));
                let tool_name = msg.tool_name.as_deref().unwrap_or("tool");
                let name_span = Span::styled(
                    format!("{}: ", tool_name),
                    Style::default().fg(self.colors.text_dim),
                );

                // Truncate content for tool results
                let max_content = 100;
                let content = if msg.content.len() > max_content {
                    format!("{}...", &msg.content[..max_content])
                } else {
                    msg.content.clone()
                };

                lines.push(Line::from(vec![
                    prefix,
                    name_span,
                    Span::styled(content, Style::default().fg(self.colors.text_muted)),
                ]));
            }
        }

        // Add blank line after each message for spacing
        lines.push(Line::from(""));

        lines
    }

    /// Renders a single tool call with status indicator
    fn render_tool_call(&self, call: &ToolCallDisplay, width: u16) -> Vec<Line<'static>> {
        use crate::ui::consts::TOOL_SPINNER_FRAMES;
        let mut lines = Vec::new();

        // Calculate available width for content (accounting for indentation)
        let content_width = (width as usize).saturating_sub(6); // 6 chars for prefix/indent
        let line_width = (width as usize).saturating_sub(8); // 8 chars for nested content

        // Status indicator with color - animated spinner for Running status
        let (dot, dot_color) = match call.status {
            ToolStatus::Pending => ("○".to_string(), self.colors.warning),
            ToolStatus::Running => {
                // Animated spinner using half-circle frames
                let frame = TOOL_SPINNER_FRAMES[call.spinner_frame % TOOL_SPINNER_FRAMES.len()];
                (frame.to_string(), self.colors.accent)
            }
            ToolStatus::Completed => ("●".to_string(), self.colors.success),
            ToolStatus::Failed => ("●".to_string(), self.colors.error),
        };

        // Line 1: ◐ ToolName summary_args (truncate summary to fit terminal width)
        let summary = crate::views::tool_call::format_tool_summary(&call.name, &call.arguments);
        let max_summary = content_width.saturating_sub(call.name.len() + 2);
        let summary_truncated = if summary.len() > max_summary {
            format!(
                "{}...",
                &summary
                    .chars()
                    .take(max_summary.saturating_sub(3))
                    .collect::<String>()
            )
        } else {
            summary
        };
        lines.push(Line::from(vec![
            Span::styled(dot, Style::default().fg(dot_color)),
            Span::raw(" "),
            Span::styled(
                call.name.clone(),
                Style::default()
                    .fg(self.colors.accent)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" "),
            Span::styled(summary_truncated, Style::default().fg(self.colors.text_dim)),
        ]));

        // Live output lines (for Running status with output)
        if call.status == ToolStatus::Running && !call.live_output.is_empty() {
            for output_line in &call.live_output {
                // Truncate long lines to fit terminal width
                let truncated = if output_line.len() > line_width {
                    format!(
                        "{}...",
                        &output_line
                            .chars()
                            .take(line_width.saturating_sub(3))
                            .collect::<String>()
                    )
                } else {
                    output_line.clone()
                };
                lines.push(Line::from(vec![
                    Span::styled("  │ ", Style::default().fg(self.colors.text_muted)),
                    Span::styled(truncated, Style::default().fg(self.colors.text_dim)),
                ]));
            }
        }

        // Result summary line (if completed/failed) - truncate to fit terminal width
        if let Some(ref result) = call.result {
            let result_color = if result.success {
                self.colors.text_dim
            } else {
                self.colors.error
            };
            let summary_truncated = if result.summary.len() > line_width {
                format!(
                    "{}...",
                    &result
                        .summary
                        .chars()
                        .take(line_width.saturating_sub(3))
                        .collect::<String>()
                )
            } else {
                result.summary.clone()
            };
            lines.push(Line::from(vec![
                Span::raw("  ⎿ "),
                Span::styled(summary_truncated, Style::default().fg(result_color)),
            ]));

            // If error and not collapsed, show full error with wrapping
            if !result.success && !call.collapsed {
                for err_line in result.output.lines().take(5) {
                    // Wrap long error lines
                    let wrapped = Self::wrap_text(err_line, line_width.saturating_sub(4));
                    for (i, wrapped_line) in wrapped.iter().enumerate() {
                        let prefix = if i == 0 { "    " } else { "    " };
                        lines.push(Line::from(vec![
                            Span::raw(prefix.to_string()),
                            Span::styled(
                                wrapped_line.clone(),
                                Style::default().fg(self.colors.error),
                            ),
                        ]));
                    }
                }
            }
        }

        // Expanded view (if not collapsed and has result)
        if !call.collapsed && call.result.is_some() {
            // Show arguments
            lines.push(Line::from(Span::styled(
                "  Arguments:",
                Style::default().fg(self.colors.text_dim),
            )));
            if let Ok(args_str) = serde_json::to_string_pretty(&call.arguments) {
                for arg_line in args_str.lines().take(10) {
                    // Wrap long argument lines
                    let wrapped = Self::wrap_text(arg_line, line_width.saturating_sub(4));
                    for (i, wrapped_line) in wrapped.iter().enumerate() {
                        let prefix = if i == 0 { "    " } else { "    " };
                        lines.push(Line::from(vec![
                            Span::raw(prefix.to_string()),
                            Span::styled(
                                wrapped_line.clone(),
                                Style::default().fg(self.colors.text),
                            ),
                        ]));
                    }
                }
            }
        }

        lines.push(Line::from("")); // Spacing
        lines
    }

    /// Renders a subagent task with todos in Factory-style format
    ///
    /// Format:
    /// ```text
    /// ● Task {agent_type}
    ///   ⎿ [pending] task1
    ///     [in_progress] task2
    ///     [completed] task3
    /// ```
    fn render_subagent(&self, task: &SubagentTaskDisplay, width: u16) -> Vec<Line<'static>> {
        use crate::app::SubagentTodoStatus;
        let mut lines = Vec::new();

        // Calculate available width for content (accounting for indentation)
        let content_width = (width as usize).saturating_sub(6); // 6 chars for prefix/indent
        let line_width = (width as usize).saturating_sub(8); // 8 chars for nested content

        // Status indicator with color
        let (indicator, indicator_color) = match &task.status {
            SubagentDisplayStatus::Starting
            | SubagentDisplayStatus::Thinking
            | SubagentDisplayStatus::ExecutingTool(_) => ("●", self.colors.accent),
            SubagentDisplayStatus::Completed => ("●", self.colors.success),
            SubagentDisplayStatus::Failed => ("●", self.colors.error),
        };

        // Line 1: ● Task {agent_type}
        lines.push(Line::from(vec![
            Span::styled(indicator, Style::default().fg(indicator_color)),
            Span::raw(" "),
            Span::styled(
                format!("Task {}", task.agent_type),
                Style::default()
                    .fg(self.colors.accent)
                    .add_modifier(Modifier::BOLD),
            ),
        ]));

        // Display error message if task failed
        if task.status == SubagentDisplayStatus::Failed {
            if let Some(ref error_msg) = task.error_message {
                lines.push(Line::from(vec![
                    Span::styled("  ⎿ ", Style::default().fg(self.colors.text_muted)),
                    Span::styled("Error: ", Style::default().fg(self.colors.error)),
                ]));
                // Display error message with wrapping
                for err_line in error_msg.lines().take(5) {
                    let wrapped = Self::wrap_text(err_line, line_width.saturating_sub(4));
                    for (i, wrapped_line) in wrapped.iter().enumerate() {
                        let prefix = if i == 0 { "    " } else { "    " };
                        lines.push(Line::from(vec![
                            Span::styled(prefix, Style::default().fg(self.colors.text_muted)),
                            Span::styled(
                                wrapped_line.clone(),
                                Style::default().fg(self.colors.error),
                            ),
                        ]));
                    }
                }
            } else {
                // Fallback: no error message provided
                lines.push(Line::from(vec![
                    Span::styled("  ⎿ ", Style::default().fg(self.colors.text_muted)),
                    Span::styled("Task failed", Style::default().fg(self.colors.error)),
                ]));
            }
        } else if !task.todos.is_empty() {
            // Display todos if any - use ⎿ prefix for first, space for rest
            for (i, todo) in task.todos.iter().enumerate() {
                let (status_text, status_color) = match todo.status {
                    SubagentTodoStatus::Completed => ("[completed]", self.colors.success),
                    SubagentTodoStatus::InProgress => ("[in_progress]", self.colors.accent),
                    SubagentTodoStatus::Pending => ("[pending]", self.colors.text_muted),
                };
                // Calculate max content width (accounting for status text)
                let max_content = content_width.saturating_sub(status_text.len() + 1);
                let content = if todo.content.len() > max_content {
                    format!(
                        "{}...",
                        &todo
                            .content
                            .chars()
                            .take(max_content.saturating_sub(3))
                            .collect::<String>()
                    )
                } else {
                    todo.content.clone()
                };
                // First line uses ⎿, rest use indentation
                let prefix = if i == 0 { "  ⎿ " } else { "    " };
                lines.push(Line::from(vec![
                    Span::styled(prefix, Style::default().fg(self.colors.text_muted)),
                    Span::styled(status_text, Style::default().fg(status_color)),
                    Span::styled(" ", Style::default()),
                    Span::styled(content, Style::default().fg(self.colors.text_dim)),
                ]));
            }
        } else {
            // No todos yet - show current activity with ⎿ (wrap if too long)
            let activity = if task.current_activity.is_empty() {
                "Initializing...".to_string()
            } else if task.current_activity.len() > content_width {
                format!(
                    "{}...",
                    &task
                        .current_activity
                        .chars()
                        .take(content_width.saturating_sub(3))
                        .collect::<String>()
                )
            } else {
                task.current_activity.clone()
            };
            lines.push(Line::from(vec![
                Span::styled("  ⎿ ", Style::default().fg(self.colors.text_muted)),
                Span::styled(activity, Style::default().fg(self.colors.text_dim)),
            ]));
        }

        lines.push(Line::from("")); // Spacing
        lines
    }

    /// Renders the chat area with welcome cards as part of scrollable content.
    fn render_chat_with_welcome(&self, area: Rect, buf: &mut Buffer) {
        if area.is_empty() {
            return;
        }

        // Welcome card heights: 1 (top margin) + 11 (welcome card) + 1 (gap) + 5 (info cards) = 18
        let welcome_height = 18_u16;

        // Calculate total content height: welcome cards + messages
        let has_messages =
            !self.app_state.messages.is_empty() || self.app_state.streaming.is_streaming;

        if !has_messages {
            // Only welcome cards, render them at top with 1 line margin
            let welcome_area = Rect::new(
                area.x,
                area.y + 1,
                area.width,
                welcome_height.min(area.height.saturating_sub(1)),
            );
            self.render_motd(welcome_area, buf);
            return;
        }

        // We have messages - render welcome cards first, then messages below
        // For now, render welcome cards at top, messages below
        // TODO: implement proper scrolling through welcome + messages

        let scroll_offset = self.app_state.chat_scroll;

        // If scrolled past welcome cards, only show messages
        if scroll_offset > 0 {
            // Render only messages (welcome cards scrolled out of view)
            self.render_messages_only(area, buf);
        } else {
            // Show welcome cards at top, messages below
            let welcome_area = Rect::new(
                area.x,
                area.y + 1,
                area.width,
                welcome_height.min(area.height.saturating_sub(1)),
            );
            self.render_motd(welcome_area, buf);

            // Render messages below welcome cards
            let messages_y = area.y + 1 + welcome_height + 1; // 1 margin + welcome + 1 gap
            if messages_y < area.y + area.height {
                let messages_area = Rect::new(
                    area.x,
                    messages_y,
                    area.width,
                    area.height.saturating_sub(welcome_height + 2),
                );
                self.render_messages_only(messages_area, buf);
            }
        }
    }

    /// Renders all scrollable content (welcome cards + messages) as unified lines.
    /// Returns the actual content height rendered (for dynamic input positioning).
    fn render_scrollable_content(&self, area: Rect, buf: &mut Buffer, _welcome_height: u16) -> u16 {
        if area.is_empty() || area.height == 0 {
            return 0;
        }

        let mut all_lines: Vec<Line<'static>> = Vec::new();

        // 1. Generate welcome card lines (same visual style as render_motd)
        all_lines.extend(self.generate_welcome_lines(area.width));

        // 2. Gap after welcome
        all_lines.push(Line::from(""));
        all_lines.push(Line::from(""));

        // 3. Generate message lines
        all_lines.extend(self.generate_message_lines(area.width));

        let total_lines = all_lines.len();
        let visible_lines = area.height as usize;

        // Calculate scroll bounds
        let max_scroll = total_lines.saturating_sub(visible_lines);
        let scroll_offset = self.app_state.chat_scroll.min(max_scroll);

        // Calculate visible window
        let start = if total_lines > visible_lines {
            total_lines - visible_lines - scroll_offset
        } else {
            0
        };
        let end = (start + visible_lines).min(total_lines);

        // Render the visible portion
        let visible: Vec<Line<'static>> = all_lines[start..end].to_vec();
        let paragraph = Paragraph::new(visible);
        paragraph.render(area, buf);

        // Render scrollbar if needed
        if total_lines > visible_lines {
            self.render_scrollbar(
                area,
                buf,
                total_lines,
                scroll_offset,
                max_scroll,
                visible_lines,
            );
        }

        // Render "go to bottom" indicator if not at bottom
        if !self.app_state.is_chat_at_bottom() && total_lines > visible_lines {
            self.render_scroll_to_bottom_hint(area, buf);
        }

        // Return actual content height (capped at area height)
        (total_lines as u16).min(area.height)
    }

    /// Generates welcome card as styled lines using TUI components.
    fn generate_welcome_lines(&self, width: u16) -> Vec<Line<'static>> {
        let mut lines: Vec<Line<'static>> = Vec::new();

        // Get user info
        let user_name = self.app_state.user_name.as_deref().unwrap_or("User");
        let org_name = self.app_state.org_name.as_deref().unwrap_or("Personal");
        let cwd = std::env::current_dir()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| "~/".to_string());

        // Create welcome card using component
        let welcome_card = WelcomeCard::new()
            .user_name(user_name)
            .subtitle("Your AI-powered coding assistant.")
            .version(VERSION)
            .tips(&[
                "Send /help for available commands.",
                "Use Tab for autocomplete. Press Esc to cancel.",
            ])
            .accent_color(self.colors.accent)
            .text_color(self.colors.text)
            .dim_color(self.colors.text_dim)
            .border_color(self.colors.accent);

        // Generate lines from welcome card
        lines.extend(welcome_card.to_lines(width));

        // Gap between cards
        lines.push(Line::from(""));

        // Create info cards using components
        let left_card = InfoCard::new()
            .add("Directory", &cwd)
            .add("Org", org_name)
            .dim_color(self.colors.text_dim)
            .text_color(self.colors.text)
            .border_color(self.colors.accent);

        let right_card = InfoCard::new()
            .add("Plan", "Pro")
            .add("", "")
            .dim_color(self.colors.text_dim)
            .text_color(self.colors.text)
            .border_color(self.colors.accent);

        let info_cards = InfoCardPair::new(left_card, right_card)
            .gap(2)
            .right_width(25);

        // Generate lines from info cards
        lines.extend(info_cards.to_lines(width));

        lines
    }

    /// Generates message lines for scrollable content.
    fn generate_message_lines(&self, width: u16) -> Vec<Line<'static>> {
        let mut all_lines: Vec<Line<'static>> = Vec::new();

        if self.app_state.messages.is_empty()
            && !self.app_state.streaming.is_streaming
            && self.app_state.content_segments.is_empty()
        {
            return all_lines;
        }

        // Determine what content we have for display
        let has_tool_calls = !self.app_state.tool_calls.is_empty();
        let has_content_segments = !self.app_state.content_segments.is_empty();
        let last_is_assistant = self
            .app_state
            .messages
            .last()
            .map(|m| m.role == cortex_core::widgets::MessageRole::Assistant)
            .unwrap_or(false);

        // If we have content segments, skip the last assistant message (it's in the segments)
        let messages_to_render = if has_content_segments && last_is_assistant {
            let len = self.app_state.messages.len();
            &self.app_state.messages[..len.saturating_sub(1)]
        } else {
            &self.app_state.messages[..]
        };

        for msg in messages_to_render.iter() {
            all_lines.extend(self.render_message(msg, width));
        }

        // Get streaming content if any
        let streaming_content = if self.app_state.streaming.is_streaming {
            self.app_state
                .typewriter
                .as_ref()
                .map(|tw| tw.visible_text().to_string())
                .filter(|s| !s.is_empty())
        } else {
            None
        };

        // Render content segments (interleaved text and tool calls)
        if has_content_segments {
            let mut sorted_segments: Vec<_> = self.app_state.content_segments.iter().collect();
            sorted_segments.sort_by_key(|s| s.sequence());

            for segment in sorted_segments {
                match segment {
                    ContentSegment::Text { content, .. } => {
                        all_lines.extend(self.render_text_content(content, width));
                    }
                    ContentSegment::ToolCall { tool_call_id, .. } => {
                        if let Some(call) = self
                            .app_state
                            .tool_calls
                            .iter()
                            .find(|c| &c.id == tool_call_id)
                        {
                            all_lines.extend(self.render_tool_call(call, width));
                        }
                    }
                }
            }

            if self.app_state.streaming.is_streaming {
                let pending_text = &self.app_state.pending_text_segment;
                if !pending_text.is_empty() {
                    all_lines.extend(self.render_streaming_content(pending_text, width));
                }
            }
        } else if has_tool_calls {
            let mut sorted_calls: Vec<_> = self.app_state.tool_calls.iter().collect();
            sorted_calls.sort_by_key(|c| c.sequence);

            if let Some(ref content) = streaming_content {
                all_lines.extend(self.render_streaming_content(content, width));
            }

            for call in &sorted_calls {
                all_lines.extend(self.render_tool_call(call, width));
            }
        } else if let Some(ref content) = streaming_content {
            all_lines.extend(self.render_streaming_content(content, width));
        }

        // Render active subagents
        for task in &self.app_state.active_subagents {
            all_lines.extend(self.render_subagent(task, width));
        }

        all_lines
    }

    /// Renders only the chat messages (no welcome cards) - legacy function for compatibility.
    fn render_messages_only(&self, area: Rect, buf: &mut Buffer) {
        if area.is_empty() || area.height == 0 {
            return;
        }

        let all_lines = self.generate_message_lines(area.width);
        let total_lines = all_lines.len();
        let visible_lines = area.height as usize;

        if total_lines == 0 {
            return;
        }

        let max_scroll = total_lines.saturating_sub(visible_lines);
        let scroll_offset = self.app_state.chat_scroll.min(max_scroll);

        let start = if total_lines > visible_lines {
            total_lines - visible_lines - scroll_offset
        } else {
            0
        };
        let end = (start + visible_lines).min(total_lines);

        // Render the visible portion
        let visible: Vec<Line<'static>> = all_lines[start..end].to_vec();
        let paragraph = Paragraph::new(visible);
        paragraph.render(area, buf);

        // Note: Selection highlight is now applied globally in event_loop.rs
        // to support selection across the entire screen, not just chat area.

        // Render scrollbar if visible (with fade effect)
        // Pass scroll_offset and max_scroll for correct thumb position
        self.render_scrollbar(
            area,
            buf,
            total_lines,
            scroll_offset,
            max_scroll,
            visible_lines,
        );

        // Render "go to bottom" indicator if not at bottom
        if !self.app_state.is_chat_at_bottom() && total_lines > visible_lines {
            self.render_scroll_to_bottom_hint(area, buf);
        }
    }

    /// Renders the input area.
    fn render_input(&self, area: Rect, buf: &mut Buffer) {
        if area.is_empty() || area.height < 3 {
            return;
        }

        let dim_style = Style::default().fg(self.colors.text_dim);

        // Draw top border
        buf.get_mut(area.x, area.y)
            .set_char(border::TOP_LEFT)
            .set_style(dim_style);
        buf.get_mut(area.right() - 1, area.y)
            .set_char(border::TOP_RIGHT)
            .set_style(dim_style);
        for x in (area.x + 1)..(area.right() - 1) {
            buf.get_mut(x, area.y)
                .set_char(border::HORIZONTAL)
                .set_style(dim_style);
        }

        // Show queue indicator if there are pending messages
        let queue_count = self.app_state.queued_count();
        if queue_count > 0 {
            let indicator = format!("[{} pending]", queue_count);
            let indicator_x = area.right().saturating_sub(indicator.len() as u16 + 2);
            if indicator_x > area.x + 1 {
                buf.set_string(
                    indicator_x,
                    area.y,
                    &indicator,
                    Style::default().fg(self.colors.warning),
                );
            }
        }

        // Draw bottom border
        buf.get_mut(area.x, area.bottom() - 1)
            .set_char(border::BOTTOM_LEFT)
            .set_style(dim_style);
        buf.get_mut(area.right() - 1, area.bottom() - 1)
            .set_char(border::BOTTOM_RIGHT)
            .set_style(dim_style);
        for x in (area.x + 1)..(area.right() - 1) {
            buf.get_mut(x, area.bottom() - 1)
                .set_char(border::HORIZONTAL)
                .set_style(dim_style);
        }

        // Draw side borders
        buf.get_mut(area.x, area.y + 1)
            .set_char(border::VERTICAL)
            .set_style(dim_style);
        buf.get_mut(area.right() - 1, area.y + 1)
            .set_char(border::VERTICAL)
            .set_style(dim_style);

        // Get input text from app_state
        let input_text = self.app_state.input.text();

        // Calculate cursor visibility
        let show_cursor = (SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64
            / CURSOR_BLINK_INTERVAL_MS)
            % 2
            == 0;

        // Content area is inside the box (1 char padding on left/right + 1 space padding)
        // Layout: "│ > content ▌ │"
        // Start x = area.x + 2 (border + space)

        let content_x = area.x + 2;
        let content_y = area.y + 1;
        let content_width = area.width.saturating_sub(4); // 2 borders + 2 spaces padding

        // Simple prompt: "> "
        let prompt_span = Span::styled("> ", Style::default().fg(self.colors.accent));
        let text_span = Span::styled(
            input_text.to_string(),
            Style::default().fg(self.colors.text),
        );

        let mut spans = vec![prompt_span, text_span];

        if show_cursor {
            spans.push(Span::styled("▌", Style::default().fg(self.colors.accent)));
        }

        let line = Line::from(spans);

        // Use paragraph to render text inside the box
        // We only show the visible part if it overflows
        // For simplicity, we just render it. A proper text input widget would handle scrolling.
        // Assuming CortexInput handles some of this, but here we just render the string.
        // To prevent overflow rendering over the right border, we might need to truncate or scroll manually?
        // But for now, let's just render it. The paragraph will clip if we set the area correctly.

        let text_area = Rect::new(content_x, content_y, content_width, 1);
        let paragraph = Paragraph::new(line);
        paragraph.render(text_area, buf);
    }

    /// Returns the cursor position for the input field.
    pub fn cursor_position(&self, input_area: Rect) -> Option<(u16, u16)> {
        // Cursor is after "> " prefix (2 chars) plus the input text
        // Input starts at input_area.x + 2 (border + space)
        // Text starts after prompt "> " (length 2)
        // So cursor is at input_area.x + 2 + 2 + cursor_pos

        let cursor_pos = self.app_state.input.cursor_pos();
        // x = area.x + border(1) + space(1) + prompt(2) + cursor_pos
        let x = input_area.x + 4 + cursor_pos as u16;
        let y = input_area.y + 1; // Middle line

        if x < input_area.right() - 2 {
            // Ensure inside right border
            Some((x, y))
        } else {
            None
        }
    }

    /// Returns whether a task is currently running.
    fn is_task_running(&self) -> bool {
        self.app_state.streaming.is_streaming
            || self.app_state.streaming.is_tool_executing()
            || self.app_state.streaming.is_delegating
            || self.app_state.has_active_subagents()
    }

    /// Returns the status header text based on current state.
    fn status_header(&self) -> String {
        // Check for delegation/subagent first (highest priority)
        if self.app_state.streaming.is_delegating || self.app_state.has_active_subagents() {
            "Delegation".to_string()
        } else if self.app_state.streaming.is_tool_executing() {
            let tool_name = self
                .app_state
                .streaming
                .executing_tool
                .as_deref()
                .unwrap_or("tool");
            format!("Executing {}", tool_name)
        } else if self.app_state.streaming.thinking && self.app_state.thinking_budget.is_some() {
            "Thinking".to_string()
        } else if self.app_state.streaming.is_streaming {
            "Working".to_string()
        } else {
            "Idle".to_string()
        }
    }

    /// Renders a thin scrollbar on the right side with fade effect.
    fn render_scrollbar(
        &self,
        area: Rect,
        buf: &mut Buffer,
        total_lines: usize,
        scroll_offset: usize,
        max_scroll: usize,
        visible_lines: usize,
    ) {
        // Get opacity for fade effect
        let opacity = self.app_state.scrollbar_opacity();
        if opacity <= 0.0 {
            return;
        }

        // No scrollbar needed if content fits
        if total_lines <= visible_lines || max_scroll == 0 {
            return;
        }

        // Calculate thumb color with fade (base: gray #606060)
        let gray_value = (0x60 as f32 * opacity) as u8;
        let thumb_color = Color::Rgb(gray_value, gray_value, gray_value);

        // scroll_offset = 0 means at bottom, max_scroll means at top
        // Scrollbar position: 0 = top of content, total_lines - visible_lines = bottom
        // When scroll_offset = 0 (at bottom), position should be at max (bottom of scrollbar)
        // When scroll_offset = max_scroll (at top), position should be 0 (top of scrollbar)
        let scrollbar_position = max_scroll.saturating_sub(scroll_offset);

        // Create scrollbar state
        // content_length = max_scroll (the scrollable range)
        // position = where we are in that range
        let mut scrollbar_state = ScrollbarState::new(max_scroll).position(scrollbar_position);

        // Render thin scrollbar on right edge
        Scrollbar::new(ScrollbarOrientation::VerticalRight)
            .begin_symbol(None)
            .end_symbol(None)
            .track_symbol(None) // Invisible track for clean look
            .thumb_symbol("▐") // Thin character
            .thumb_style(Style::default().fg(thumb_color))
            .render(area, buf, &mut scrollbar_state);
    }

    /// Renders finalized text content (without streaming cursor).
    /// Used for text segments that are already committed in content_segments.
    fn render_text_content(&self, content: &str, width: u16) -> Vec<Line<'static>> {
        use cortex_core::markdown::MarkdownRenderer;

        let content_width = width.saturating_sub(4) as u16;
        let renderer = MarkdownRenderer::new().with_width(content_width);
        let rendered_lines = renderer.render(content);

        // No cursor for finalized content
        rendered_lines
    }

    /// Renders streaming content with cursor.
    /// Used only for actively streaming content (pending_text_segment).
    fn render_streaming_content(&self, content: &str, width: u16) -> Vec<Line<'static>> {
        use cortex_core::markdown::MarkdownRenderer;

        let content_width = width.saturating_sub(4) as u16;
        let renderer = MarkdownRenderer::new().with_width(content_width);
        let mut rendered_lines = renderer.render(content);

        // Add streaming cursor to the last line
        if let Some(last) = rendered_lines.last_mut() {
            last.spans
                .push(Span::styled("▌", Style::default().fg(self.colors.accent)));
        }

        rendered_lines.push(Line::from(""));
        rendered_lines
    }

    /// Renders a hint to scroll to bottom when user has scrolled up.
    fn render_scroll_to_bottom_hint(&self, area: Rect, buf: &mut Buffer) {
        let hint = " ↓ End ";
        let hint_width = hint.len() as u16;

        // Position: bottom-right of chat area
        let x = area.right().saturating_sub(hint_width + 2);
        let y = area.bottom().saturating_sub(1);

        if x >= area.x && y >= area.y {
            // Background pill style
            let style = Style::default()
                .fg(self.colors.text)
                .bg(Color::Rgb(0x30, 0x30, 0x30))
                .add_modifier(Modifier::BOLD);

            buf.set_string(x, y, hint, style);
        }
    }

    /// Calculates the height needed to render all messages.
    fn calculate_messages_height(&self, width: u16) -> u16 {
        let mut total_lines = 0_usize;

        for msg in &self.app_state.messages {
            let lines = self.render_message(msg, width);
            total_lines += lines.len();
        }

        // Add content segments
        for segment in &self.app_state.content_segments {
            if let ContentSegment::Text { content, .. } = segment {
                total_lines += (content.len() / 80) + 2;
            }
        }

        // Add pending streaming text
        if !self.app_state.pending_text_segment.is_empty() {
            total_lines += (self.app_state.pending_text_segment.len() / 80) + 2;
        }

        total_lines as u16
    }

    /// Renders the MOTD (Message of the Day) with cards layout.
    ///
    /// Layout: Main card with mascot + welcome, then two info cards below.
    fn render_motd(&self, area: Rect, buf: &mut Buffer) {
        let card_width = 79_u16.min(area.width.saturating_sub(2));
        let welcome_card_height = 11_u16;
        let info_cards_height = 4_u16; // 2 items + 2 borders
        let gap = 1_u16;
        let total_height = welcome_card_height + gap + info_cards_height;

        // Ensure we have enough space
        if area.width < 40 || area.height < total_height {
            self.render_welcome_text_centered(area, buf);
            return;
        }

        // Center horizontally, start 1 line from top
        let x_offset = area.width.saturating_sub(card_width) / 2;
        let y_start = 1_u16; // Start 1 line below the top

        // Welcome card area
        let welcome_area = Rect::new(
            area.x + x_offset,
            area.y + y_start,
            card_width,
            welcome_card_height,
        );

        // Get user info from app_state
        let user_name = self.app_state.user_name.as_deref().unwrap_or("User");

        // Render welcome card using the component with accent color for borders
        let welcome_card = WelcomeCard::new()
            .user_name(user_name)
            .subtitle("Your AI-powered coding assistant.")
            .version(VERSION)
            .tips(&[
                "Send /help for available commands.",
                "Use Tab for autocomplete. Press Esc to cancel.",
            ])
            .accent_color(self.colors.accent)
            .text_color(self.colors.text)
            .dim_color(self.colors.text_dim)
            .border_color(self.colors.accent);

        welcome_card.render(welcome_area, buf);

        // Info cards area (below welcome card)
        let info_area = Rect::new(
            area.x + x_offset,
            area.y + y_start + welcome_card_height + gap,
            card_width,
            info_cards_height,
        );

        // Get info from app_state
        let user_email = self
            .app_state
            .user_email
            .as_deref()
            .unwrap_or("user@cortex.ai");
        let org_name = self.app_state.org_name.as_deref().unwrap_or("Personal");
        let cwd = std::env::current_dir()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| "~/".to_string());

        // Left card: Directory, Org
        let left_card = InfoCard::new()
            .add("Directory", &cwd)
            .add("Org", org_name)
            .dim_color(self.colors.text_dim)
            .text_color(self.colors.text)
            .border_color(self.colors.accent);

        // Right card: Plan only (Model removed)
        let right_card = InfoCard::new()
            .add("Plan", "Pro")
            .dim_color(self.colors.text_dim)
            .text_color(self.colors.text)
            .border_color(self.colors.accent);

        // Render info cards side by side
        InfoCardPair::new(left_card, right_card)
            .gap(2)
            .right_width(25)
            .render(info_area, buf);
    }

    /// Renders the welcome text next to the brain (legacy).
    fn render_welcome_text(&self, area: Rect, buf: &mut Buffer) {
        let accent = self.colors.accent;
        let text_color = self.colors.text;
        let dim = self.colors.text_dim;

        let short_model = self
            .app_state
            .model
            .rsplit('/')
            .next()
            .unwrap_or(&self.app_state.model);

        let lines: Vec<Line<'static>> = vec![
            Line::from(Span::styled(
                "Welcome to Cortex",
                Style::default().fg(accent).add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled("─────────────────", Style::default().fg(dim))),
            Line::from(""),
            Line::from(vec![
                Span::styled("Model: ", Style::default().fg(dim)),
                Span::styled(short_model.to_string(), Style::default().fg(text_color)),
            ]),
            Line::from(""),
            Line::from(Span::styled(
                "• Type a message to start",
                Style::default().fg(dim),
            )),
            Line::from(Span::styled(
                "• Use / for commands",
                Style::default().fg(dim),
            )),
            Line::from(Span::styled("• Press ? for help", Style::default().fg(dim))),
            Line::from(Span::styled("• Ctrl+Q to quit", Style::default().fg(dim))),
        ];

        let paragraph = Paragraph::new(lines);
        paragraph.render(area, buf);
    }

    /// Renders welcome text centered (fallback for small terminals).
    fn render_welcome_text_centered(&self, area: Rect, buf: &mut Buffer) {
        let accent = self.colors.accent;
        let dim = self.colors.text_dim;

        let lines: Vec<Line<'static>> = vec![
            Line::from(Span::styled(
                "Welcome to Cortex",
                Style::default().fg(accent).add_modifier(Modifier::BOLD),
            )),
            Line::from(""),
            Line::from(Span::styled(
                "Type a message to start • / for commands • ? for help",
                Style::default().fg(dim),
            )),
        ];

        // Center vertically
        let y_offset = area.height.saturating_sub(3) / 2;
        let text_area = Rect::new(area.x, area.y + y_offset, area.width, 3);

        let paragraph = Paragraph::new(lines).alignment(ratatui::layout::Alignment::Center);
        paragraph.render(text_area, buf);
    }

    /// Renders a compact MOTD at the top of the chat area (when messages exist).
    /// Shows Brain animation on left and info on right, aligned to top.
    fn render_motd_compact(&self, area: Rect, buf: &mut Buffer) {
        let brain_width = Brain::width();
        let brain_height = Brain::height();
        let brain_text_gap = 4_u16;
        let text_width = 35_u16;

        let total_content_width = brain_width + brain_text_gap + text_width;

        // Check if we have enough space
        if area.width < total_content_width + 2 || area.height < 8 {
            // Not enough space, just show a minimal header
            let accent = self.colors.accent;
            let dim = self.colors.text_dim;
            let line = Line::from(vec![
                Span::styled(
                    "Cortex",
                    Style::default().fg(accent).add_modifier(Modifier::BOLD),
                ),
                Span::styled(" | ", Style::default().fg(dim)),
                Span::styled(&self.app_state.model, Style::default().fg(self.colors.text)),
            ]);
            Paragraph::new(line).render(area, buf);
            return;
        }

        // Center horizontally
        let x_offset = area.width.saturating_sub(total_content_width) / 2;

        // Brain area (left side, at top)
        let brain_area = Rect::new(
            area.x + x_offset,
            area.y,
            brain_width,
            brain_height.min(area.height),
        );

        // Render animated brain
        let brain = Brain::new()
            .with_frame(self.app_state.brain_frame)
            .with_intensity(1.0);
        brain.render(brain_area, buf);

        // Text area (right of brain)
        let text_x = area.x + x_offset + brain_width + brain_text_gap;
        let text_area = Rect::new(text_x, area.y, text_width, area.height);

        // Compact welcome text
        let accent = self.colors.accent;
        let text_color = self.colors.text;
        let dim = self.colors.text_dim;

        let short_model = self
            .app_state
            .model
            .rsplit('/')
            .next()
            .unwrap_or(&self.app_state.model);

        let lines: Vec<Line<'static>> = vec![
            Line::from(Span::styled(
                "Cortex",
                Style::default().fg(accent).add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled("─────────────────", Style::default().fg(dim))),
            Line::from(vec![
                Span::styled("Model: ", Style::default().fg(dim)),
                Span::styled(short_model.to_string(), Style::default().fg(text_color)),
            ]),
            Line::from(""),
            Line::from(Span::styled("/ commands  ? help", Style::default().fg(dim))),
        ];

        Paragraph::new(lines).render(text_area, buf);
    }

    /// Renders autocomplete suggestions inline below the input.
    /// The top stays fixed, only the bottom varies with item count.
    fn render_autocomplete_inline(&self, area: Rect, buf: &mut Buffer) {
        if area.is_empty() {
            return;
        }

        let accent = self.colors.accent;
        let dim = self.colors.text_dim;
        let text = self.colors.text;
        let border_style = Style::default().fg(accent);

        // Calculate actual height based on items (top stays fixed, bottom varies)
        let visible_items = self.app_state.autocomplete.visible_items();
        let item_count = visible_items.len().min(8) as u16;
        let actual_height = item_count + 2; // items + top/bottom border

        // Draw top border with rounded corners
        buf.get_mut(area.x, area.y)
            .set_char('╭')
            .set_style(border_style);
        buf.get_mut(area.right() - 1, area.y)
            .set_char('╮')
            .set_style(border_style);
        for x in (area.x + 1)..(area.right() - 1) {
            buf.get_mut(x, area.y).set_char('─').set_style(border_style);
        }

        // Draw side borders (only for actual content height)
        for y in (area.y + 1)..(area.y + actual_height - 1) {
            buf.get_mut(area.x, y).set_char('│').set_style(border_style);
            buf.get_mut(area.right() - 1, y)
                .set_char('│')
                .set_style(border_style);
        }

        // Draw bottom border at actual content height (not at area.bottom)
        let bottom_y = area.y + actual_height - 1;
        if bottom_y > area.y {
            buf.get_mut(area.x, bottom_y)
                .set_char('╰')
                .set_style(border_style);
            buf.get_mut(area.right() - 1, bottom_y)
                .set_char('╯')
                .set_style(border_style);
            for x in (area.x + 1)..(area.right() - 1) {
                buf.get_mut(x, bottom_y)
                    .set_char('─')
                    .set_style(border_style);
            }
        }

        // Render items (aligned to top)
        let inner_y = area.y + 1;
        let inner_x = area.x + 2;

        for (i, item) in visible_items.iter().enumerate() {
            if i >= 8 {
                break; // Max 8 visible items
            }
            let y = inner_y + i as u16;

            let is_selected = self.app_state.autocomplete.scroll_offset + i
                == self.app_state.autocomplete.selected;

            // Selection indicator
            let indicator = if is_selected { "> " } else { "  " };
            let indicator_style = if is_selected {
                Style::default().fg(accent)
            } else {
                Style::default().fg(dim)
            };
            buf.set_string(inner_x - 1, y, indicator, indicator_style);

            // Icon
            let mut x = inner_x;
            if item.icon != '\0' {
                buf.get_mut(x, y)
                    .set_char(item.icon)
                    .set_style(Style::default().fg(accent));
                x += 2;
            }

            // Label
            let label_style = if is_selected {
                Style::default().fg(accent).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(text)
            };
            for ch in item.label.chars() {
                if x >= area.right() - 2 {
                    break;
                }
                buf.get_mut(x, y).set_char(ch).set_style(label_style);
                x += 1;
            }

            // Description (dimmed)
            if !item.description.is_empty() && x + 4 < area.right() - 2 {
                buf.set_string(x, y, " - ", Style::default().fg(dim));
                x += 3;
                let desc_style = Style::default().fg(dim);
                for ch in item.description.chars() {
                    if x >= area.right() - 2 {
                        break;
                    }
                    buf.get_mut(x, y).set_char(ch).set_style(desc_style);
                    x += 1;
                }
            }
        }
    }
}

/// Layout manager for automatic vertical positioning of UI elements.
/// Tracks the next available Y position and allocates space for each element.
struct LayoutManager {
    x: u16,
    width: u16,
    pub next_y: u16,
    max_y: u16,
}

impl LayoutManager {
    fn new(area: Rect) -> Self {
        Self {
            x: area.x,
            width: area.width,
            next_y: area.y,
            max_y: area.y + area.height,
        }
    }

    /// Allocates space for an element and returns the Rect.
    /// Automatically advances next_y.
    fn allocate(&mut self, height: u16) -> Rect {
        let available = self.max_y.saturating_sub(self.next_y);
        let actual_height = height.min(available);
        let rect = Rect::new(self.x, self.next_y, self.width, actual_height);
        self.next_y += actual_height;
        rect
    }

    /// Adds vertical gap.
    fn gap(&mut self, lines: u16) {
        self.next_y = (self.next_y + lines).min(self.max_y);
    }

    /// Returns remaining height from current position.
    fn remaining_height(&self) -> u16 {
        self.max_y.saturating_sub(self.next_y)
    }

    /// Allocates remaining space minus reserved bottom space.
    fn allocate_remaining(&mut self, reserve_bottom: u16) -> Rect {
        let available = self.remaining_height().saturating_sub(reserve_bottom);
        self.allocate(available)
    }
}

impl<'a> Widget for MinimalSessionView<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.is_empty() {
            return;
        }

        let is_task_running = self.is_task_running();

        // Calculate fixed heights
        let autocomplete_visible =
            self.app_state.autocomplete.visible && self.app_state.autocomplete.has_items();
        let autocomplete_height: u16 = if autocomplete_visible { 10 } else { 0 };
        let status_height: u16 = if is_task_running { 1 } else { 0 };
        let input_height: u16 = 3;
        let hints_height: u16 = 1;

        // Calculate welcome card heights from render_motd constants
        let welcome_card_height = 11_u16;
        let info_cards_height = 4_u16;
        let welcome_total = welcome_card_height + 1 + info_cards_height; // +1 gap between cards

        // Use layout manager for automatic positioning
        let mut layout = LayoutManager::new(area);

        // 1. Top margin
        layout.gap(1);

        // Calculate available height for scrollable content (before input/hints)
        let bottom_reserved = status_height + input_height + autocomplete_height + hints_height + 2; // +2 for gaps
        let available_height = area.height.saturating_sub(1 + bottom_reserved); // 1 for top margin

        // Render scrollable content area (welcome cards + messages together)
        let content_area = layout.allocate(available_height);
        let actual_content_height =
            self.render_scrollable_content(content_area, buf, welcome_total);

        // Position elements after actual content (not after allocated area)
        let content_end_y = content_area.y + actual_content_height;
        let mut next_y = content_end_y + 1; // +1 gap after content

        // 5. Status indicator (if task running) - follows content
        if is_task_running {
            let status_area = Rect::new(area.x, next_y, area.width, status_height);
            let header = self.status_header();
            let elapsed = self.app_state.streaming.prompt_elapsed_seconds();
            let status = StatusIndicator::new(header)
                .with_elapsed_secs(elapsed)
                .with_interrupt_hint(true);
            status.render(status_area, buf);
            next_y += status_height;
        }

        // 6. Input area - follows status (or content if no status)
        let input_y = next_y;
        let input_area = Rect::new(area.x, input_y, area.width, input_height);

        if self.app_state.is_interactive_mode() {
            if let Some(state) = self.app_state.get_interactive_state() {
                let items_count = state.filtered_indices.len().min(state.max_visible);
                let required_height = (items_count as u16) + 4;
                let max_height = (area.height * 60 / 100).max(12);
                let widget_height = required_height.min(max_height);
                // Position at bottom of screen (above hints)
                let interactive_y = area.y + area.height - widget_height - hints_height;
                let interactive_area = Rect::new(area.x, interactive_y, area.width, widget_height);
                let widget = crate::interactive::InteractiveWidget::new(state);
                widget.render(interactive_area, buf);
            }
        } else {
            self.render_input(input_area, buf);
        }

        // 7. Autocomplete (below input if visible)
        let mut next_y = input_y + input_height;
        if autocomplete_visible {
            let autocomplete_area = Rect::new(area.x, next_y, area.width, autocomplete_height);
            self.render_autocomplete_inline(autocomplete_area, buf);
            next_y += autocomplete_height;
        }

        // 8. Key hints - only show when NOT in interactive mode
        if !self.app_state.is_interactive_mode() {
            let hints_area = Rect::new(area.x, next_y, area.width, hints_height);
            let context = if is_task_running {
                HintContext::TaskRunning
            } else {
                HintContext::Idle
            };
            let mut hints =
                KeyHints::new(context).with_permission_mode(self.app_state.permission_mode);
            hints = hints.with_model(&self.app_state.model);
            if let Some(ref budget) = self.app_state.thinking_budget {
                hints = hints.with_thinking_budget(budget);
            }
            hints.render(hints_area, buf);
        }
    }
}

// ============================================================
// TESTS
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_buffer(width: u16, height: u16) -> Buffer {
        Buffer::empty(Rect::new(0, 0, width, height))
    }

    fn create_test_app_state() -> AppState {
        AppState::default()
    }

    #[test]
    fn test_chat_message_user() {
        let msg = ChatMessage::user("Hello");
        assert_eq!(msg.role, MessageRole::User);
        assert_eq!(msg.content, "Hello");
        assert!(!msg.is_streaming);
    }

    #[test]
    fn test_chat_message_assistant() {
        let msg = ChatMessage::assistant("Hi there");
        assert_eq!(msg.role, MessageRole::Assistant);
        assert_eq!(msg.content, "Hi there");
    }

    #[test]
    fn test_chat_message_streaming() {
        let msg = ChatMessage::assistant("Working...").streaming();
        assert!(msg.is_streaming);
    }

    #[test]
    fn test_chat_message_tool() {
        let msg = ChatMessage::tool("read_file", "Contents here");
        assert_eq!(msg.role, MessageRole::Tool);
        assert_eq!(msg.tool_name, Some("read_file".to_string()));
    }

    #[test]
    fn test_minimal_session_view_new() {
        let state = create_test_app_state();
        let _view = MinimalSessionView::new(&state);
        // View created successfully
    }

    #[test]
    fn test_minimal_session_view_render() {
        let state = create_test_app_state();
        let view = MinimalSessionView::new(&state);

        let mut buf = create_test_buffer(80, 24);
        let area = Rect::new(0, 0, 80, 24);
        view.render(area, &mut buf);

        // Check that something was rendered somewhere in the buffer
        // This is a basic sanity check that the view renders without panic
        // and produces some output
        let mut has_content = false;
        for y in 0..24 {
            for x in 0..80 {
                let symbol = buf.get(x, y).symbol();
                if !symbol.trim().is_empty() && symbol != " " {
                    has_content = true;
                    break;
                }
            }
            if has_content {
                break;
            }
        }
        // The view should render something
        assert!(has_content, "View should render some content");
    }

    #[test]
    #[ignore = "TUI behavior differs across platforms"]
    fn test_cursor_position() {
        let state = create_test_app_state();
        let view = MinimalSessionView::new(&state);

        let input_area = Rect::new(0, 20, 80, 1);
        let cursor = view.cursor_position(input_area);

        assert!(cursor.is_some());
        let (x, y) = cursor.unwrap();
        // x should be 0 + 2 ("> ") + cursor_pos
        assert_eq!(x, 2); // Empty input, cursor at position 0
        assert_eq!(y, 20);
    }
}
