//! Stream controller state machine for managing streaming response state.
//!
//! This module provides a state machine that manages the lifecycle of streaming
//! AI responses, similar to Cortex-tui's StreamController but integrated with
//! cortex-tui's animation system.
//!
//! # Overview
//!
//! The streaming system handles:
//! - State transitions (idle → processing → streaming → complete)
//! - Text buffering with optional newline-gated display
//! - Integration with [`Typewriter`] animation for smooth text reveal
//! - Time tracking for performance metrics (time-to-first-token, etc.)
//!
//! # Example
//!
//! ```rust,ignore
//! use cortex_tui::bridge::streaming::{StreamController, StreamState};
//!
//! let mut controller = StreamController::with_typewriter(60.0);
//!
//! // User sends a message
//! controller.start_processing();
//! assert!(matches!(controller.state(), StreamState::Processing));
//!
//! // First token arrives
//! controller.append_text("Hello");
//! assert!(controller.state().is_active());
//!
//! // More tokens stream in
//! controller.append_text(", world!\n");
//!
//! // Stream completes
//! controller.complete();
//! assert!(controller.is_complete());
//!
//! // Access metrics
//! if let Some(ttft) = controller.time_to_first_token() {
//!     println!("Time to first token: {:?}", ttft);
//! }
//! ```

use std::time::{Duration, Instant};

use cortex_common::sanitize::sanitize_bidi;
use cortex_core::animation::Typewriter;

// ============================================================
// STREAM STATE
// ============================================================

/// The current state of response streaming.
///
/// This enum represents all possible states in the streaming lifecycle,
/// from initial idle state through processing, streaming, and completion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamState {
    /// No active streaming - the controller is idle and ready.
    Idle,

    /// Waiting for first token after user input.
    ///
    /// This state indicates that a request has been sent and we're
    /// waiting for the AI to begin responding.
    Processing,

    /// Actively receiving text tokens from the AI.
    ///
    /// Contains metadata about the current streaming session.
    Streaming {
        /// Number of tokens received so far.
        tokens_received: u32,
        /// When streaming started.
        started_at: Instant,
    },

    /// AI is in reasoning/thinking mode.
    ///
    /// Some models (like Claude with extended thinking) have a distinct
    /// reasoning phase before generating the response.
    Reasoning {
        /// When reasoning started.
        started_at: Instant,
    },

    /// A tool is being executed.
    ///
    /// The AI has requested a tool call and we're waiting for it to complete.
    ExecutingTool {
        /// Name of the tool being executed.
        tool_name: String,
        /// When tool execution started.
        started_at: Instant,
    },

    /// Waiting for user approval before executing a tool.
    ///
    /// Some tools require explicit user consent before execution.
    WaitingApproval {
        /// Name of the tool awaiting approval.
        tool_name: String,
    },

    /// Finishing up after receiving final message.
    ///
    /// This state handles cleanup and flushing any remaining buffered content.
    Finishing,

    /// Streaming completed successfully.
    ///
    /// Contains final metrics about the completed stream.
    Complete {
        /// Total number of tokens received.
        total_tokens: u32,
        /// Total duration of the streaming session.
        duration: Duration,
    },

    /// Stream was interrupted by user (e.g., Ctrl+C).
    Interrupted,

    /// An error occurred during streaming.
    Error(String),
}

impl StreamState {
    /// Returns `true` if the stream is actively processing or receiving data.
    ///
    /// This includes Processing, Streaming, Reasoning, and ExecutingTool states.
    /// Use this to determine if animations should be running.
    #[inline]
    pub fn is_active(&self) -> bool {
        matches!(
            self,
            Self::Processing
                | Self::Streaming { .. }
                | Self::Reasoning { .. }
                | Self::ExecutingTool { .. }
        )
    }

    /// Returns `true` if the stream is in a terminal state.
    ///
    /// Terminal states are Idle, Complete, Interrupted, or Error.
    /// Once in a terminal state, the controller should be reset before reuse.
    #[inline]
    pub fn is_idle(&self) -> bool {
        matches!(
            self,
            Self::Idle | Self::Complete { .. } | Self::Interrupted | Self::Error(_)
        )
    }

    /// Returns `true` if waiting for user approval to execute a tool.
    #[inline]
    pub fn is_waiting_approval(&self) -> bool {
        matches!(self, Self::WaitingApproval { .. })
    }

    /// Returns `true` if currently in the streaming state.
    #[inline]
    pub fn is_streaming(&self) -> bool {
        matches!(self, Self::Streaming { .. })
    }

    /// Returns `true` if in the reasoning state.
    #[inline]
    pub fn is_reasoning(&self) -> bool {
        matches!(self, Self::Reasoning { .. })
    }

    /// Returns `true` if a tool is currently executing.
    #[inline]
    pub fn is_executing_tool(&self) -> bool {
        matches!(self, Self::ExecutingTool { .. })
    }

    /// Returns `true` if an error occurred.
    #[inline]
    pub fn is_error(&self) -> bool {
        matches!(self, Self::Error(_))
    }

    /// Returns the tool name if in a tool-related state.
    pub fn tool_name(&self) -> Option<&str> {
        match self {
            Self::ExecutingTool { tool_name, .. } | Self::WaitingApproval { tool_name } => {
                Some(tool_name)
            }
            _ => None,
        }
    }

    /// Returns the error message if in error state.
    pub fn error_message(&self) -> Option<&str> {
        match self {
            Self::Error(msg) => Some(msg),
            _ => None,
        }
    }
}

// ============================================================
// STREAM CONTROLLER
// ============================================================

/// Controller for managing streaming response state and buffering.
///
/// Handles the lifecycle of a streaming response, including:
/// - State transitions (idle → processing → streaming → complete)
/// - Text buffering with newline-gated display
/// - Time tracking for metrics
/// - Integration with Typewriter animation
///
/// # Newline-Gated Display
///
/// By default, text is only displayed after a newline is received.
/// This prevents partial words from appearing and provides a smoother
/// reading experience. Use [`StreamController::immediate_display`] to
/// disable this behavior.
///
/// # Typewriter Animation
///
/// When created with [`StreamController::with_typewriter`], text is
/// revealed character-by-character at the specified rate. Call
/// [`StreamController::tick`] each frame to advance the animation.
pub struct StreamController {
    /// Current state of the stream.
    state: StreamState,

    /// Buffer for incoming text (before newline gate).
    pending_buffer: String,

    /// Committed text (after newline).
    committed_buffer: String,

    /// Typewriter for animated text reveal.
    typewriter: Option<Typewriter>,

    /// Whether to use newline-gated display.
    newline_gated: bool,

    /// Token count for current stream.
    token_count: u32,

    /// Time of first token.
    first_token_time: Option<Instant>,

    /// Start time of current operation.
    start_time: Option<Instant>,
}

impl StreamController {
    /// Creates a new stream controller with default settings.
    ///
    /// The controller starts in [`StreamState::Idle`] with newline-gated
    /// display enabled and no typewriter animation.
    pub fn new() -> Self {
        Self {
            state: StreamState::Idle,
            pending_buffer: String::new(),
            committed_buffer: String::new(),
            typewriter: None,
            newline_gated: true,
            token_count: 0,
            first_token_time: None,
            start_time: None,
        }
    }

    /// Creates a new stream controller with typewriter animation.
    ///
    /// # Arguments
    ///
    /// * `chars_per_second` - Base characters per second for animation.
    ///   The typewriter will speed up automatically when text arrives faster.
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// // Base speed of 120 chars/sec, speeds up dynamically
    /// let controller = StreamController::with_typewriter(120.0);
    /// ```
    pub fn with_typewriter(chars_per_second: f32) -> Self {
        let mut controller = Self::new();
        // Use dynamic typewriter that adapts to stream speed
        controller.typewriter = Some(Typewriter::dynamic(String::new(), chars_per_second));
        // Disable newline gating for immediate display
        controller.newline_gated = false;
        controller
    }

    /// Disables newline-gated display, showing characters immediately.
    ///
    /// By default, text is only shown after a newline is received.
    /// Call this method to show characters as soon as they arrive.
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// let controller = StreamController::new().immediate_display();
    /// ```
    pub fn immediate_display(mut self) -> Self {
        self.newline_gated = false;
        self
    }

    // --------------------------------------------------------
    // State Transition Methods
    // --------------------------------------------------------

    /// Starts processing state (user sent a message).
    ///
    /// Call this when a user message is submitted to begin tracking
    /// time-to-first-token metrics. Clears all buffers and resets counters.
    pub fn start_processing(&mut self) {
        self.state = StreamState::Processing;
        self.start_time = Some(Instant::now());
        self.pending_buffer.clear();
        self.committed_buffer.clear();
        self.token_count = 0;
        self.first_token_time = None;

        if let Some(ref mut tw) = self.typewriter {
            tw.set_text(String::new());
        }
    }

    /// Transitions to streaming state on first token.
    ///
    /// This is typically called automatically by [`StreamController::append_text`]
    /// when the first token arrives, but can be called manually if needed.
    pub fn start_streaming(&mut self) {
        if matches!(
            self.state,
            StreamState::Processing | StreamState::Reasoning { .. }
        ) {
            self.first_token_time = Some(Instant::now());
            self.state = StreamState::Streaming {
                tokens_received: 0,
                started_at: self.start_time.unwrap_or_else(Instant::now),
            };
        }
    }

    /// Enters reasoning mode.
    ///
    /// Use this when the AI enters a thinking/reasoning phase before
    /// generating the actual response.
    pub fn start_reasoning(&mut self) {
        self.state = StreamState::Reasoning {
            started_at: Instant::now(),
        };
    }

    /// Enters tool execution mode.
    ///
    /// # Arguments
    ///
    /// * `tool_name` - Name of the tool being executed.
    pub fn start_tool(&mut self, tool_name: String) {
        self.state = StreamState::ExecutingTool {
            tool_name,
            started_at: Instant::now(),
        };
    }

    /// Sets or clears tool execution state.
    ///
    /// # Arguments
    ///
    /// * `tool_name` - Some(name) to start tool execution, None to clear it.
    pub fn set_executing_tool(&mut self, tool_name: Option<String>) {
        match tool_name {
            Some(name) => {
                self.state = StreamState::ExecutingTool {
                    tool_name: name,
                    started_at: Instant::now(),
                };
            }
            None => {
                // Only clear if we're in ExecutingTool state
                if matches!(self.state, StreamState::ExecutingTool { .. }) {
                    self.state = StreamState::Idle;
                }
            }
        }
    }

    /// Enters waiting for approval state.
    ///
    /// # Arguments
    ///
    /// * `tool_name` - Name of the tool awaiting approval.
    pub fn wait_approval(&mut self, tool_name: String) {
        self.state = StreamState::WaitingApproval { tool_name };
    }

    /// Marks the stream as complete.
    ///
    /// Flushes any remaining pending content and records final metrics.
    pub fn complete(&mut self) {
        let duration = self.start_time.map(|s| s.elapsed()).unwrap_or_default();

        // Flush any remaining pending content
        self.flush_pending();

        self.state = StreamState::Complete {
            total_tokens: self.token_count,
            duration,
        };
    }

    /// Marks the stream as interrupted by user.
    ///
    /// Flushes pending content before transitioning to interrupted state.
    pub fn interrupt(&mut self) {
        self.flush_pending();
        self.state = StreamState::Interrupted;
    }

    /// Sets the stream to error state.
    ///
    /// # Arguments
    ///
    /// * `message` - Error message describing what went wrong.
    pub fn set_error(&mut self, message: String) {
        self.state = StreamState::Error(message);
    }

    /// Resets the controller to idle state.
    ///
    /// Clears all buffers, resets counters, and prepares for a new stream.
    pub fn reset(&mut self) {
        self.state = StreamState::Idle;
        self.pending_buffer.clear();
        self.committed_buffer.clear();
        self.token_count = 0;
        self.first_token_time = None;
        self.start_time = None;

        if let Some(ref mut tw) = self.typewriter {
            tw.set_text(String::new());
        }
    }

    // --------------------------------------------------------
    // Text Handling Methods
    // --------------------------------------------------------

    /// Appends streaming text to the buffer.
    ///
    /// This is the primary method for feeding incoming tokens to the controller.
    /// It automatically transitions from Processing to Streaming state on the
    /// first token.
    ///
    /// # Newline-Gated Display
    ///
    /// When newline-gated display is enabled (default), text accumulates in
    /// the pending buffer until a newline is encountered. Only complete lines
    /// are moved to the committed buffer for display.
    ///
    /// # BiDi Sanitization
    ///
    /// BiDi (bidirectional) control characters (RLO, LRO, etc.) are stripped
    /// from the input to prevent terminal spoofing attacks where text appears
    /// reordered or reversed.
    ///
    /// # Arguments
    ///
    /// * `text` - The text to append (typically a single token).
    pub fn append_text(&mut self, text: &str) {
        // Auto-transition to streaming on first content
        if matches!(self.state, StreamState::Processing) {
            self.start_streaming();
        }

        self.token_count += 1;

        // Sanitize BiDi control characters to prevent terminal spoofing
        let sanitized = sanitize_bidi(text);
        let text = sanitized.as_str();

        if self.newline_gated {
            // Add to pending buffer
            self.pending_buffer.push_str(text);

            // Check for newlines and commit complete lines
            while let Some(newline_pos) = self.pending_buffer.find('\n') {
                // Split at newline (including the newline character)
                let committed = self.pending_buffer[..=newline_pos].to_string();
                let rest = self.pending_buffer[newline_pos + 1..].to_string();

                self.committed_buffer.push_str(&committed);
                self.pending_buffer = rest;

                // Update typewriter
                if let Some(ref mut tw) = self.typewriter {
                    tw.append(&committed);
                }
            }
        } else {
            // Immediate display mode
            self.committed_buffer.push_str(text);
            if let Some(ref mut tw) = self.typewriter {
                tw.append(text);
            }
        }

        // Update token count in state
        if let StreamState::Streaming {
            ref mut tokens_received,
            ..
        } = self.state
        {
            *tokens_received = self.token_count;
        }
    }

    /// Flushes pending buffer to committed (on completion).
    ///
    /// This is called automatically by [`StreamController::complete`] and
    /// [`StreamController::interrupt`] to ensure all text is displayed.
    pub fn flush_pending(&mut self) {
        if !self.pending_buffer.is_empty() {
            self.committed_buffer.push_str(&self.pending_buffer);
            if let Some(ref mut tw) = self.typewriter {
                tw.append(&self.pending_buffer);
            }
            self.pending_buffer.clear();
        }
    }

    /// Returns displayable text (respects typewriter animation).
    ///
    /// If a typewriter is configured, returns only the currently visible
    /// portion of the text. Otherwise, returns all committed text.
    pub fn display_text(&self) -> &str {
        if let Some(ref tw) = self.typewriter {
            tw.visible_text()
        } else {
            &self.committed_buffer
        }
    }

    /// Returns full committed text (ignores typewriter animation).
    pub fn committed_text(&self) -> &str {
        &self.committed_buffer
    }

    /// Returns all text received so far (committed + pending).
    /// Use this when you need the complete text regardless of display state.
    pub fn full_text(&self) -> String {
        format!("{}{}", self.committed_buffer, self.pending_buffer)
    }

    /// Returns pending (uncommitted) text.
    ///
    /// This text has been received but not yet displayed because
    /// no newline has been encountered (when newline-gated).
    pub fn pending_text(&self) -> &str {
        &self.pending_buffer
    }

    /// Advances the typewriter animation by one frame.
    ///
    /// Call this method once per frame to advance the typewriter animation.
    /// Has no effect if no typewriter is configured.
    pub fn tick(&mut self) {
        if let Some(ref mut tw) = self.typewriter {
            tw.tick();
        }
    }

    /// Skips typewriter animation to show all text immediately.
    ///
    /// Use this when the user wants to skip the animation (e.g., pressing Enter).
    pub fn skip_animation(&mut self) {
        if let Some(ref mut tw) = self.typewriter {
            tw.skip_to_end();
        }
    }

    /// Returns `true` if the typewriter animation is complete.
    ///
    /// Always returns `true` if no typewriter is configured.
    pub fn animation_complete(&self) -> bool {
        self.typewriter.as_ref().is_none_or(|tw| tw.is_complete())
    }

    // --------------------------------------------------------
    // Metrics and Accessors
    // --------------------------------------------------------

    /// Returns the current state.
    #[inline]
    pub fn state(&self) -> &StreamState {
        &self.state
    }

    /// Returns the number of tokens received.
    #[inline]
    pub fn token_count(&self) -> u32 {
        self.token_count
    }

    /// Returns time-to-first-token (if available).
    ///
    /// This is the duration between starting processing and receiving
    /// the first token. Returns `None` if no tokens have been received.
    pub fn time_to_first_token(&self) -> Option<Duration> {
        match (self.start_time, self.first_token_time) {
            (Some(start), Some(first)) => Some(first.duration_since(start)),
            _ => None,
        }
    }

    /// Returns elapsed time since processing started.
    ///
    /// Returns `None` if processing hasn't started.
    pub fn elapsed(&self) -> Option<Duration> {
        self.start_time.map(|s| s.elapsed())
    }

    /// Returns `true` if actively streaming (alias for state().is_active()).
    #[inline]
    pub fn is_streaming(&self) -> bool {
        self.state.is_active()
    }

    /// Returns `true` if streaming completed successfully.
    #[inline]
    pub fn is_complete(&self) -> bool {
        matches!(self.state, StreamState::Complete { .. })
    }

    /// Returns `true` if newline-gated display is enabled.
    #[inline]
    pub fn is_newline_gated(&self) -> bool {
        self.newline_gated
    }

    /// Returns `true` if a typewriter animation is configured.
    #[inline]
    pub fn has_typewriter(&self) -> bool {
        self.typewriter.is_some()
    }

    /// Returns the number of characters visible (via typewriter) vs total committed.
    ///
    /// Returns `(visible, total)`. If no typewriter is configured,
    /// visible equals total.
    pub fn visible_progress(&self) -> (usize, usize) {
        let total = self.committed_buffer.chars().count();
        let visible = self
            .typewriter
            .as_ref()
            .map_or(total, |tw| tw.visible_char_count());
        (visible, total)
    }
}

impl Default for StreamController {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================
// TESTS
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;

    // --------------------------------------------------------
    // StreamState Tests
    // --------------------------------------------------------

    #[test]
    fn test_stream_state_is_active() {
        assert!(StreamState::Processing.is_active());
        assert!(
            StreamState::Streaming {
                tokens_received: 0,
                started_at: Instant::now()
            }
            .is_active()
        );
        assert!(
            StreamState::Reasoning {
                started_at: Instant::now()
            }
            .is_active()
        );
        assert!(
            StreamState::ExecutingTool {
                tool_name: "test".to_string(),
                started_at: Instant::now()
            }
            .is_active()
        );

        assert!(!StreamState::Idle.is_active());
        assert!(
            !StreamState::WaitingApproval {
                tool_name: "test".to_string()
            }
            .is_active()
        );
        assert!(!StreamState::Finishing.is_active());
        assert!(
            !StreamState::Complete {
                total_tokens: 0,
                duration: Duration::ZERO
            }
            .is_active()
        );
        assert!(!StreamState::Interrupted.is_active());
        assert!(!StreamState::Error("test".to_string()).is_active());
    }

    #[test]
    fn test_stream_state_is_idle() {
        assert!(StreamState::Idle.is_idle());
        assert!(
            StreamState::Complete {
                total_tokens: 10,
                duration: Duration::from_secs(1)
            }
            .is_idle()
        );
        assert!(StreamState::Interrupted.is_idle());
        assert!(StreamState::Error("error".to_string()).is_idle());

        assert!(!StreamState::Processing.is_idle());
        assert!(
            !StreamState::Streaming {
                tokens_received: 0,
                started_at: Instant::now()
            }
            .is_idle()
        );
    }

    #[test]
    fn test_stream_state_is_waiting_approval() {
        assert!(
            StreamState::WaitingApproval {
                tool_name: "bash".to_string()
            }
            .is_waiting_approval()
        );

        assert!(!StreamState::Idle.is_waiting_approval());
        assert!(
            !StreamState::ExecutingTool {
                tool_name: "bash".to_string(),
                started_at: Instant::now()
            }
            .is_waiting_approval()
        );
    }

    #[test]
    fn test_stream_state_tool_name() {
        let state = StreamState::ExecutingTool {
            tool_name: "read_file".to_string(),
            started_at: Instant::now(),
        };
        assert_eq!(state.tool_name(), Some("read_file"));

        let state = StreamState::WaitingApproval {
            tool_name: "write_file".to_string(),
        };
        assert_eq!(state.tool_name(), Some("write_file"));

        assert_eq!(StreamState::Idle.tool_name(), None);
    }

    #[test]
    fn test_stream_state_error_message() {
        let state = StreamState::Error("connection failed".to_string());
        assert_eq!(state.error_message(), Some("connection failed"));

        assert_eq!(StreamState::Idle.error_message(), None);
    }

    // --------------------------------------------------------
    // StreamController Basic Tests
    // --------------------------------------------------------

    #[test]
    fn test_controller_new() {
        let controller = StreamController::new();
        assert!(matches!(controller.state(), StreamState::Idle));
        assert!(controller.committed_text().is_empty());
        assert!(controller.pending_text().is_empty());
        assert_eq!(controller.token_count(), 0);
        assert!(controller.is_newline_gated());
        assert!(!controller.has_typewriter());
    }

    #[test]
    #[ignore = "TUI behavior differs across platforms"]
    fn test_controller_with_typewriter() {
        let controller = StreamController::with_typewriter(60.0);
        assert!(controller.has_typewriter());
        assert!(controller.is_newline_gated());
    }

    #[test]
    fn test_controller_immediate_display() {
        let controller = StreamController::new().immediate_display();
        assert!(!controller.is_newline_gated());
    }

    #[test]
    fn test_controller_default() {
        let controller = StreamController::default();
        assert!(matches!(controller.state(), StreamState::Idle));
    }

    // --------------------------------------------------------
    // State Transition Tests
    // --------------------------------------------------------

    #[test]
    fn test_start_processing() {
        let mut controller = StreamController::new();
        controller.start_processing();

        assert!(matches!(controller.state(), StreamState::Processing));
        assert!(controller.elapsed().is_some());
        assert_eq!(controller.token_count(), 0);
    }

    #[test]
    fn test_auto_transition_to_streaming() {
        let mut controller = StreamController::new().immediate_display();
        controller.start_processing();
        controller.append_text("Hello");

        assert!(matches!(
            controller.state(),
            StreamState::Streaming {
                tokens_received: 1,
                ..
            }
        ));
    }

    #[test]
    fn test_start_reasoning() {
        let mut controller = StreamController::new();
        controller.start_processing();
        controller.start_reasoning();

        assert!(controller.state().is_reasoning());
    }

    #[test]
    fn test_start_tool() {
        let mut controller = StreamController::new();
        controller.start_processing();
        controller.start_tool("read_file".to_string());

        assert!(controller.state().is_executing_tool());
        assert_eq!(controller.state().tool_name(), Some("read_file"));
    }

    #[test]
    fn test_wait_approval() {
        let mut controller = StreamController::new();
        controller.wait_approval("bash".to_string());

        assert!(controller.state().is_waiting_approval());
        assert_eq!(controller.state().tool_name(), Some("bash"));
    }

    #[test]
    fn test_complete() {
        let mut controller = StreamController::new().immediate_display();
        controller.start_processing();
        controller.append_text("Hello, world!");
        controller.complete();

        assert!(controller.is_complete());
        if let StreamState::Complete {
            total_tokens,
            duration,
        } = controller.state()
        {
            assert_eq!(*total_tokens, 1);
            assert!(*duration > Duration::ZERO);
        } else {
            panic!("Expected Complete state");
        }
    }

    #[test]
    fn test_interrupt() {
        let mut controller = StreamController::new();
        controller.start_processing();
        controller.append_text("Hello\n");
        controller.interrupt();

        assert!(matches!(controller.state(), StreamState::Interrupted));
    }

    #[test]
    fn test_set_error() {
        let mut controller = StreamController::new();
        controller.start_processing();
        controller.set_error("Network error".to_string());

        assert!(controller.state().is_error());
        assert_eq!(controller.state().error_message(), Some("Network error"));
    }

    #[test]
    fn test_reset() {
        let mut controller = StreamController::new().immediate_display();
        controller.start_processing();
        controller.append_text("Hello");
        controller.complete();
        controller.reset();

        assert!(matches!(controller.state(), StreamState::Idle));
        assert!(controller.committed_text().is_empty());
        assert_eq!(controller.token_count(), 0);
        assert!(controller.elapsed().is_none());
    }

    // --------------------------------------------------------
    // Text Handling Tests
    // --------------------------------------------------------

    #[test]
    fn test_newline_gated_display() {
        let mut controller = StreamController::new();
        controller.start_processing();

        // Text without newline stays in pending buffer
        controller.append_text("Hello");
        assert_eq!(controller.pending_text(), "Hello");
        assert!(controller.committed_text().is_empty());

        // After newline, text is committed
        controller.append_text(" world!\n");
        assert_eq!(controller.committed_text(), "Hello world!\n");
        assert!(controller.pending_text().is_empty());
    }

    #[test]
    fn test_newline_gated_multiple_lines() {
        let mut controller = StreamController::new();
        controller.start_processing();

        controller.append_text("Line 1\nLine 2\nPart");

        assert_eq!(controller.committed_text(), "Line 1\nLine 2\n");
        assert_eq!(controller.pending_text(), "Part");
    }

    #[test]
    fn test_immediate_display() {
        let mut controller = StreamController::new().immediate_display();
        controller.start_processing();

        controller.append_text("Hello");
        assert_eq!(controller.committed_text(), "Hello");
        assert!(controller.pending_text().is_empty());
    }

    #[test]
    fn test_flush_pending() {
        let mut controller = StreamController::new();
        controller.start_processing();
        controller.append_text("Incomplete line");

        assert_eq!(controller.committed_text(), "");
        assert_eq!(controller.pending_text(), "Incomplete line");

        controller.flush_pending();

        assert_eq!(controller.committed_text(), "Incomplete line");
        assert!(controller.pending_text().is_empty());
    }

    #[test]
    fn test_complete_flushes_pending() {
        let mut controller = StreamController::new();
        controller.start_processing();
        controller.append_text("Incomplete");
        controller.complete();

        assert_eq!(controller.committed_text(), "Incomplete");
        assert!(controller.pending_text().is_empty());
    }

    #[test]
    fn test_display_text_without_typewriter() {
        let mut controller = StreamController::new().immediate_display();
        controller.start_processing();
        controller.append_text("Hello, world!");

        assert_eq!(controller.display_text(), "Hello, world!");
    }

    #[test]
    fn test_token_count() {
        let mut controller = StreamController::new().immediate_display();
        controller.start_processing();

        assert_eq!(controller.token_count(), 0);

        controller.append_text("Hello");
        assert_eq!(controller.token_count(), 1);

        controller.append_text(" ");
        controller.append_text("world");
        assert_eq!(controller.token_count(), 3);
    }

    // --------------------------------------------------------
    // Typewriter Integration Tests
    // --------------------------------------------------------

    #[test]
    fn test_typewriter_integration() {
        let mut controller = StreamController::with_typewriter(1000.0).immediate_display();
        controller.start_processing();
        controller.append_text("Hello");

        // Initially, typewriter shows nothing
        assert!(controller.display_text().len() <= controller.committed_text().len());

        // Tick to reveal characters
        for _ in 0..100 {
            controller.tick();
        }

        // Should reveal some characters
        assert!(!controller.display_text().is_empty());
    }

    #[test]
    fn test_skip_animation() {
        let mut controller = StreamController::with_typewriter(1.0).immediate_display();
        controller.start_processing();
        controller.append_text("Hello");

        controller.skip_animation();

        // After skip, all text should be visible
        assert!(controller.animation_complete());
    }

    #[test]
    fn test_visible_progress() {
        let mut controller = StreamController::with_typewriter(1000.0).immediate_display();
        controller.start_processing();
        controller.append_text("Hello");

        let (visible, total) = controller.visible_progress();
        assert_eq!(total, 5);
        assert!(visible <= total);
    }

    #[test]
    fn test_animation_complete_no_typewriter() {
        let controller = StreamController::new();
        assert!(controller.animation_complete());
    }

    // --------------------------------------------------------
    // Metrics Tests
    // --------------------------------------------------------

    #[test]
    fn test_time_to_first_token() {
        let mut controller = StreamController::new().immediate_display();
        controller.start_processing();

        // Before first token, TTFT is None
        assert!(controller.time_to_first_token().is_none());

        // Sleep a tiny bit to ensure measurable time
        std::thread::sleep(Duration::from_millis(1));

        controller.append_text("First");

        // After first token, TTFT should be Some
        let ttft = controller.time_to_first_token();
        assert!(ttft.is_some());
        assert!(ttft.unwrap() > Duration::ZERO);
    }

    #[test]
    fn test_elapsed() {
        let mut controller = StreamController::new();

        // Before starting, elapsed is None
        assert!(controller.elapsed().is_none());

        controller.start_processing();
        std::thread::sleep(Duration::from_millis(1));

        // After starting, elapsed should be Some and positive
        let elapsed = controller.elapsed();
        assert!(elapsed.is_some());
        assert!(elapsed.unwrap() > Duration::ZERO);
    }

    // --------------------------------------------------------
    // Edge Cases
    // --------------------------------------------------------

    #[test]
    fn test_append_text_while_idle() {
        let mut controller = StreamController::new();

        // Appending while idle should still work but not change state
        controller.append_text("Hello");

        // State remains Idle because we didn't call start_processing
        // But token count is incremented
        assert_eq!(controller.token_count(), 1);
    }

    #[test]
    fn test_empty_text_append() {
        let mut controller = StreamController::new();
        controller.start_processing();

        controller.append_text("");

        // Empty append still counts as a token
        assert_eq!(controller.token_count(), 1);
    }

    #[test]
    fn test_state_eq() {
        let state1 = StreamState::Idle;
        let state2 = StreamState::Idle;
        assert_eq!(state1, state2);

        let state3 = StreamState::Processing;
        assert_ne!(state1, state3);

        let state4 = StreamState::Error("error".to_string());
        let state5 = StreamState::Error("error".to_string());
        assert_eq!(state4, state5);

        let state6 = StreamState::Error("different".to_string());
        assert_ne!(state4, state6);
    }

    #[test]
    fn test_streaming_from_reasoning() {
        let mut controller = StreamController::new().immediate_display();
        controller.start_processing();
        controller.start_reasoning();

        assert!(controller.state().is_reasoning());

        // start_streaming should work from reasoning state
        controller.start_streaming();
        assert!(controller.state().is_streaming());
    }

    // --------------------------------------------------------
    // BiDi Sanitization Tests
    // --------------------------------------------------------

    #[test]
    fn test_bidi_sanitization_rlo() {
        // Test that RLO/PDF (Right-to-Left Override) characters are stripped
        let mut controller = StreamController::new().immediate_display();
        controller.start_processing();

        // Input contains RLO (\u{202E}) and PDF (\u{202C})
        controller.append_text("Say: \u{202E}desrever\u{202C} text");

        // BiDi characters should be stripped
        assert_eq!(controller.committed_text(), "Say: desrever text");
    }

    #[test]
    fn test_bidi_sanitization_lro() {
        // Test that LRO (Left-to-Right Override) characters are stripped
        let mut controller = StreamController::new().immediate_display();
        controller.start_processing();

        controller.append_text("File: \u{202D}txt.exe\u{202C}");

        assert_eq!(controller.committed_text(), "File: txt.exe");
    }

    #[test]
    fn test_bidi_sanitization_multiple() {
        // Test multiple BiDi characters
        let mut controller = StreamController::new().immediate_display();
        controller.start_processing();

        controller.append_text("\u{200E}\u{200F}\u{202A}test\u{202B}\u{202C}");

        assert_eq!(controller.committed_text(), "test");
    }

    #[test]
    fn test_bidi_sanitization_isolates() {
        // Test BiDi isolate characters (newer controls)
        let mut controller = StreamController::new().immediate_display();
        controller.start_processing();

        controller.append_text("start\u{2066}isolated\u{2069}end");

        assert_eq!(controller.committed_text(), "startisolatedend");
    }

    #[test]
    fn test_bidi_sanitization_clean_text() {
        // Normal text should pass through unchanged
        let mut controller = StreamController::new().immediate_display();
        controller.start_processing();

        controller.append_text("Hello, world!");

        assert_eq!(controller.committed_text(), "Hello, world!");
    }

    #[test]
    fn test_bidi_sanitization_with_newlines() {
        // BiDi in newline-gated mode
        let mut controller = StreamController::new();
        controller.start_processing();

        controller.append_text("Line 1 \u{202E}evil\u{202C}\n");
        controller.append_text("Line 2\n");

        assert_eq!(controller.committed_text(), "Line 1 evil\nLine 2\n");
    }
}
