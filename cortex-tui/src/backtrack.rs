//! TUI Backtracking System
//!
//! Allows navigation through conversation history and rollback to previous states.
//! Inspired by OpenAI Codex's app_backtrack.rs implementation.
//!
//! # Usage
//!
//! - Press `Esc` once to prime backtrack mode
//! - Press `Esc` again to open the transcript overlay
//! - Use arrow keys to navigate between user messages
//! - Press `Enter` to confirm rollback to selected state

use std::path::PathBuf;

/// State for the backtracking system.
#[derive(Debug, Default)]
pub struct BacktrackState {
    /// True when Esc has primed backtrack mode.
    pub primed: bool,

    /// Session/thread ID of the base conversation.
    pub base_id: Option<String>,

    /// Index of the currently highlighted user message (1-indexed).
    pub nth_user_message: usize,

    /// True when transcript overlay shows backtrack preview.
    pub overlay_preview_active: bool,

    /// Pending rollback awaiting confirmation.
    pub pending_rollback: Option<PendingBacktrackRollback>,
}

impl BacktrackState {
    /// Create a new backtrack state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Reset the backtrack state.
    pub fn reset(&mut self) {
        self.primed = false;
        self.overlay_preview_active = false;
        self.pending_rollback = None;
    }

    /// Prime backtrack mode (first Esc press).
    pub fn prime(&mut self) {
        self.primed = true;
    }

    /// Check if backtrack mode is active.
    pub fn is_active(&self) -> bool {
        self.primed || self.overlay_preview_active
    }

    /// Activate the overlay preview (second Esc press).
    pub fn activate_overlay(&mut self, total_user_messages: usize) {
        if total_user_messages > 0 {
            self.overlay_preview_active = true;
            self.nth_user_message = total_user_messages;
        }
    }

    /// Move selection to previous user message.
    pub fn select_previous(&mut self) {
        if self.nth_user_message > 1 {
            self.nth_user_message -= 1;
        }
    }

    /// Move selection to next user message.
    pub fn select_next(&mut self, total_user_messages: usize) {
        if self.nth_user_message < total_user_messages {
            self.nth_user_message += 1;
        }
    }

    /// Set pending rollback.
    pub fn set_pending_rollback(&mut self, rollback: PendingBacktrackRollback) {
        self.pending_rollback = Some(rollback);
    }

    /// Clear pending rollback.
    pub fn clear_pending(&mut self) {
        self.pending_rollback = None;
    }

    /// Check if a rollback is pending.
    pub fn has_pending_rollback(&self) -> bool {
        self.pending_rollback.is_some()
    }
}

/// Pending rollback operation.
#[derive(Debug, Clone)]
pub struct PendingBacktrackRollback {
    /// Number of turns to roll back.
    pub num_turns: u32,

    /// Selection that triggered the rollback.
    pub selection: BacktrackSelection,
}

/// Selection of a user message for backtracking.
#[derive(Debug, Clone)]
pub struct BacktrackSelection {
    /// Index of the selected user message (1-indexed).
    pub nth_user_message: usize,

    /// Prefill text for the composer (the selected message).
    pub prefill: String,

    /// Text elements from the selected message.
    pub text_elements: Vec<TextElement>,

    /// Local image paths from the selected message.
    pub local_image_paths: Vec<PathBuf>,
}

impl BacktrackSelection {
    /// Create a new backtrack selection.
    pub fn new(nth_user_message: usize, prefill: impl Into<String>) -> Self {
        Self {
            nth_user_message,
            prefill: prefill.into(),
            text_elements: Vec::new(),
            local_image_paths: Vec::new(),
        }
    }

    /// Add a text element.
    pub fn with_text_element(mut self, element: TextElement) -> Self {
        self.text_elements.push(element);
        self
    }

    /// Add an image path.
    pub fn with_image(mut self, path: PathBuf) -> Self {
        self.local_image_paths.push(path);
        self
    }
}

/// A text element from a message.
#[derive(Debug, Clone)]
pub struct TextElement {
    /// The text content.
    pub content: String,

    /// Element type.
    pub element_type: TextElementType,
}

/// Type of text element.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextElementType {
    /// Plain text.
    Text,

    /// Code block.
    Code,

    /// Inline code.
    InlineCode,

    /// Link.
    Link,
}

impl TextElement {
    /// Create a plain text element.
    pub fn text(content: impl Into<String>) -> Self {
        Self {
            content: content.into(),
            element_type: TextElementType::Text,
        }
    }

    /// Create a code element.
    pub fn code(content: impl Into<String>) -> Self {
        Self {
            content: content.into(),
            element_type: TextElementType::Code,
        }
    }
}

/// Count user messages in a transcript.
pub fn count_user_messages<T>(messages: &[T], is_user: impl Fn(&T) -> bool) -> usize {
    messages.iter().filter(|m| is_user(m)).count()
}

/// Get the Nth user message from a transcript.
pub fn get_nth_user_message<'a, T>(
    messages: &'a [T],
    n: usize,
    is_user: impl Fn(&T) -> bool,
) -> Option<&'a T> {
    messages
        .iter()
        .filter(|m| is_user(m))
        .nth(n.saturating_sub(1))
}

/// Calculate the number of turns to roll back.
pub fn calculate_rollback_turns(total_user_messages: usize, selected_nth: usize) -> u32 {
    let num_turns = total_user_messages.saturating_sub(selected_nth);
    u32::try_from(num_turns).unwrap_or(u32::MAX)
}

/// Keyboard hint for backtrack mode.
pub fn backtrack_hint(primed: bool, overlay_active: bool) -> &'static str {
    if overlay_active {
        "←/→: navigate | Enter: confirm | Esc: cancel"
    } else if primed {
        "Press Esc again to open backtrack view"
    } else {
        ""
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_backtrack_state() {
        let mut state = BacktrackState::new();

        assert!(!state.is_active());

        state.prime();
        assert!(state.is_active());

        state.activate_overlay(5);
        assert!(state.overlay_preview_active);
        assert_eq!(state.nth_user_message, 5);

        state.select_previous();
        assert_eq!(state.nth_user_message, 4);

        state.select_next(5);
        assert_eq!(state.nth_user_message, 5);

        state.reset();
        assert!(!state.is_active());
    }

    #[test]
    fn test_calculate_rollback_turns() {
        assert_eq!(calculate_rollback_turns(10, 10), 0);
        assert_eq!(calculate_rollback_turns(10, 8), 2);
        assert_eq!(calculate_rollback_turns(10, 1), 9);
    }

    #[test]
    fn test_count_user_messages() {
        let messages = vec![true, false, true, false, true];
        assert_eq!(count_user_messages(&messages, |&m| m), 3);
    }
}
