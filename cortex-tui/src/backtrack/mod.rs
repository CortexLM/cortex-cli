//! Backtrack System - Esc-Esc-Enter navigation for conversation history.
//!
//! This module implements a state machine for backtracking through conversation history.
//! The user can press Esc twice in quick succession to open a history overlay,
//! then navigate with Esc/arrow keys and confirm rollback with Enter.
//!
//! ## State Machine
//!
//! ```text
//! ┌───────────────────────────────────────────────────────────────────┐
//! │                          Idle                                     │
//! │   (default state, waiting for first Esc)                          │
//! └───────────────────────┬───────────────────────────────────────────┘
//!                         │ Esc pressed
//!                         ▼
//! ┌───────────────────────────────────────────────────────────────────┐
//! │                      Primed { since }                             │
//! │   (first Esc received, waiting for second within timeout)         │
//! │   - Timeout (500ms) -> returns to Idle                            │
//! │   - Any other key -> returns to Idle                              │
//! └───────────────────────┬───────────────────────────────────────────┘
//!                         │ Second Esc within timeout
//!                         ▼
//! ┌───────────────────────────────────────────────────────────────────┐
//! │                  OverlayOpen { position }                         │
//! │   (history overlay visible, user can navigate)                    │
//! │   - Esc/Left: step back in history                                │
//! │   - Right: step forward in history                                │
//! │   - Enter: confirm rollback                                       │
//! │   - q/Escape held: close overlay                                  │
//! └───────────────────────────────────────────────────────────────────┘
//! ```
//!
//! ## Integration
//!
//! See the [`integration`] module for helpers to integrate with the TUI event loop.

mod integration;

pub use integration::{
    BacktrackError, BacktrackIntegration, check_backtrack_timeout, handle_backtrack_key,
    process_backtrack_action,
};

use std::time::{Duration, Instant};

/// The current phase of the backtrack state machine.
#[derive(Debug, Clone, PartialEq)]
pub enum BacktrackPhase {
    /// Default state - no backtrack action in progress.
    Idle,
    /// First Esc has been pressed, waiting for second Esc within timeout.
    Primed {
        /// When the first Esc was pressed.
        since: Instant,
    },
    /// History overlay is open and user is navigating.
    OverlayOpen {
        /// Current position in the history (0 = most recent).
        position: usize,
    },
}

impl Default for BacktrackPhase {
    fn default() -> Self {
        Self::Idle
    }
}

/// Main state container for the backtrack system.
#[derive(Debug)]
pub struct BacktrackState {
    /// Current phase of the state machine.
    phase: BacktrackPhase,
    /// Timeout for the primed state (default: 500ms).
    prime_timeout: Duration,
    /// History entries available for backtracking.
    history: Vec<HistoryEntry>,
    /// Turn ID of a pending rollback confirmation (if any).
    pending_rollback: Option<usize>,
}

/// A single entry in the conversation history that can be rolled back to.
#[derive(Debug, Clone)]
pub struct HistoryEntry {
    /// Unique identifier for this turn.
    pub turn_id: String,
    /// The user's message text for display.
    pub user_message: String,
    /// When this turn occurred.
    pub timestamp: Instant,
}

/// Actions that can result from handling backtrack input.
#[derive(Debug, Clone, PartialEq)]
pub enum BacktrackAction {
    /// No action needed.
    None,
    /// Show the history overlay.
    ShowOverlay,
    /// Step back one position in history.
    StepBack,
    /// Step forward one position in history.
    StepForward,
    /// Confirm rollback to the specified turn.
    ConfirmRollback {
        /// The turn ID to roll back to.
        turn_id: String,
    },
    /// Close the history overlay without action.
    CloseOverlay,
}

impl Default for BacktrackState {
    fn default() -> Self {
        Self::new()
    }
}

impl BacktrackState {
    /// Create a new BacktrackState with default settings.
    pub fn new() -> Self {
        Self {
            phase: BacktrackPhase::Idle,
            prime_timeout: Duration::from_millis(500),
            history: Vec::new(),
            pending_rollback: None,
        }
    }

    /// Create a new BacktrackState with a custom timeout.
    pub fn with_timeout(timeout: Duration) -> Self {
        Self {
            phase: BacktrackPhase::Idle,
            prime_timeout: timeout,
            history: Vec::new(),
            pending_rollback: None,
        }
    }

    /// Get the current phase.
    pub fn phase(&self) -> &BacktrackPhase {
        &self.phase
    }

    /// Check if the overlay is currently open.
    pub fn is_overlay_open(&self) -> bool {
        matches!(self.phase, BacktrackPhase::OverlayOpen { .. })
    }

    /// Check if in primed state (waiting for second Esc).
    pub fn is_primed(&self) -> bool {
        matches!(self.phase, BacktrackPhase::Primed { .. })
    }

    /// Get current position in overlay (if open).
    pub fn overlay_position(&self) -> Option<usize> {
        match &self.phase {
            BacktrackPhase::OverlayOpen { position } => Some(*position),
            _ => None,
        }
    }

    /// Get the history entries.
    pub fn history(&self) -> &[HistoryEntry] {
        &self.history
    }

    /// Get the currently selected history entry (if overlay is open).
    pub fn selected_entry(&self) -> Option<&HistoryEntry> {
        match &self.phase {
            BacktrackPhase::OverlayOpen { position } => self.history.get(*position),
            _ => None,
        }
    }

    /// Add a history entry for a user turn.
    pub fn push_history(&mut self, turn_id: String, user_message: String) {
        self.history.push(HistoryEntry {
            turn_id,
            user_message,
            timestamp: Instant::now(),
        });
    }

    /// Clear all history (e.g., on session reset).
    pub fn clear_history(&mut self) {
        self.history.clear();
        self.reset();
    }

    /// Trim history to keep only entries before a certain index.
    pub fn trim_history(&mut self, keep_before: usize) {
        if keep_before < self.history.len() {
            self.history.truncate(keep_before);
        }
    }

    /// Handle an Esc key press.
    ///
    /// Returns the action to take based on the current state.
    pub fn handle_esc(&mut self) -> BacktrackAction {
        match &self.phase {
            BacktrackPhase::Idle => {
                // First Esc: enter primed state
                self.phase = BacktrackPhase::Primed {
                    since: Instant::now(),
                };
                BacktrackAction::None
            }
            BacktrackPhase::Primed { since } => {
                // Second Esc within timeout: open overlay
                if since.elapsed() < self.prime_timeout {
                    if self.history.is_empty() {
                        // No history to show, reset to idle
                        self.phase = BacktrackPhase::Idle;
                        BacktrackAction::None
                    } else {
                        self.phase = BacktrackPhase::OverlayOpen { position: 0 };
                        BacktrackAction::ShowOverlay
                    }
                } else {
                    // Timeout expired: re-prime
                    self.phase = BacktrackPhase::Primed {
                        since: Instant::now(),
                    };
                    BacktrackAction::None
                }
            }
            BacktrackPhase::OverlayOpen { position } => {
                // Esc in overlay: step back in history
                let max_pos = self.history.len().saturating_sub(1);
                let new_pos = (*position).saturating_add(1).min(max_pos);
                self.phase = BacktrackPhase::OverlayOpen { position: new_pos };
                BacktrackAction::StepBack
            }
        }
    }

    /// Handle an Enter key press.
    ///
    /// Only meaningful when overlay is open - confirms the rollback.
    pub fn handle_enter(&mut self) -> BacktrackAction {
        match &self.phase {
            BacktrackPhase::OverlayOpen { position } => {
                if let Some(entry) = self.history.get(*position) {
                    let turn_id = entry.turn_id.clone();
                    self.pending_rollback = Some(*position);
                    self.phase = BacktrackPhase::Idle;
                    BacktrackAction::ConfirmRollback { turn_id }
                } else {
                    self.phase = BacktrackPhase::Idle;
                    BacktrackAction::CloseOverlay
                }
            }
            _ => BacktrackAction::None,
        }
    }

    /// Handle arrow right / forward navigation.
    ///
    /// Only meaningful when overlay is open - steps forward in history.
    pub fn handle_forward(&mut self) -> BacktrackAction {
        match &self.phase {
            BacktrackPhase::OverlayOpen { position } => {
                if *position > 0 {
                    let new_pos = position.saturating_sub(1);
                    self.phase = BacktrackPhase::OverlayOpen { position: new_pos };
                    BacktrackAction::StepForward
                } else {
                    BacktrackAction::None
                }
            }
            _ => BacktrackAction::None,
        }
    }

    /// Handle any other key press.
    ///
    /// Resets primed state if active, ignored otherwise.
    pub fn handle_other_key(&mut self) {
        if matches!(self.phase, BacktrackPhase::Primed { .. }) {
            self.phase = BacktrackPhase::Idle;
        }
    }

    /// Handle close overlay request (e.g., 'q' key).
    pub fn handle_close(&mut self) -> BacktrackAction {
        if self.is_overlay_open() {
            self.phase = BacktrackPhase::Idle;
            BacktrackAction::CloseOverlay
        } else {
            BacktrackAction::None
        }
    }

    /// Check if the primed state has expired and reset if needed.
    ///
    /// Should be called periodically (e.g., on tick events).
    pub fn check_timeout(&mut self) {
        if let BacktrackPhase::Primed { since } = &self.phase {
            if since.elapsed() >= self.prime_timeout {
                self.phase = BacktrackPhase::Idle;
            }
        }
    }

    /// Reset all backtrack state to idle.
    pub fn reset(&mut self) {
        self.phase = BacktrackPhase::Idle;
        self.pending_rollback = None;
    }

    /// Complete a pending rollback (call after engine confirms).
    pub fn complete_rollback(&mut self) {
        if let Some(position) = self.pending_rollback.take() {
            // Trim history to the rollback point
            self.trim_history(position);
        }
    }

    /// Cancel a pending rollback (call if engine rejects).
    pub fn cancel_rollback(&mut self) {
        self.pending_rollback = None;
    }

    /// Check if there's a pending rollback.
    pub fn has_pending_rollback(&self) -> bool {
        self.pending_rollback.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread::sleep;

    #[test]
    fn test_initial_state_is_idle() {
        let state = BacktrackState::new();
        assert_eq!(*state.phase(), BacktrackPhase::Idle);
        assert!(!state.is_primed());
        assert!(!state.is_overlay_open());
    }

    #[test]
    fn test_first_esc_primes() {
        let mut state = BacktrackState::new();
        let action = state.handle_esc();
        assert_eq!(action, BacktrackAction::None);
        assert!(state.is_primed());
    }

    #[test]
    fn test_second_esc_within_timeout_opens_overlay() {
        let mut state = BacktrackState::new();
        state.push_history("turn1".to_string(), "Hello".to_string());

        state.handle_esc(); // Prime
        let action = state.handle_esc(); // Open overlay
        assert_eq!(action, BacktrackAction::ShowOverlay);
        assert!(state.is_overlay_open());
        assert_eq!(state.overlay_position(), Some(0));
    }

    #[test]
    fn test_second_esc_after_timeout_reprimes() {
        let mut state = BacktrackState::with_timeout(Duration::from_millis(50));
        state.push_history("turn1".to_string(), "Hello".to_string());

        state.handle_esc(); // Prime
        sleep(Duration::from_millis(100)); // Wait for timeout
        let action = state.handle_esc(); // Should re-prime, not open
        assert_eq!(action, BacktrackAction::None);
        assert!(state.is_primed());
    }

    #[test]
    fn test_other_key_resets_primed() {
        let mut state = BacktrackState::new();
        state.handle_esc(); // Prime
        assert!(state.is_primed());

        state.handle_other_key();
        assert!(!state.is_primed());
        assert_eq!(*state.phase(), BacktrackPhase::Idle);
    }

    #[test]
    fn test_esc_in_overlay_steps_back() {
        let mut state = BacktrackState::new();
        state.push_history("turn1".to_string(), "First".to_string());
        state.push_history("turn2".to_string(), "Second".to_string());
        state.push_history("turn3".to_string(), "Third".to_string());

        state.handle_esc();
        state.handle_esc(); // Open at position 0

        let action = state.handle_esc(); // Step to position 1
        assert_eq!(action, BacktrackAction::StepBack);
        assert_eq!(state.overlay_position(), Some(1));

        let action = state.handle_esc(); // Step to position 2
        assert_eq!(action, BacktrackAction::StepBack);
        assert_eq!(state.overlay_position(), Some(2));

        // At max position, stays there
        let action = state.handle_esc();
        assert_eq!(action, BacktrackAction::StepBack);
        assert_eq!(state.overlay_position(), Some(2));
    }

    #[test]
    fn test_forward_steps_forward() {
        let mut state = BacktrackState::new();
        state.push_history("turn1".to_string(), "First".to_string());
        state.push_history("turn2".to_string(), "Second".to_string());

        state.handle_esc();
        state.handle_esc(); // Open at position 0
        state.handle_esc(); // Step to position 1

        let action = state.handle_forward(); // Back to position 0
        assert_eq!(action, BacktrackAction::StepForward);
        assert_eq!(state.overlay_position(), Some(0));

        // At position 0, can't go forward
        let action = state.handle_forward();
        assert_eq!(action, BacktrackAction::None);
    }

    #[test]
    fn test_enter_confirms_rollback() {
        let mut state = BacktrackState::new();
        state.push_history("turn1".to_string(), "First".to_string());
        state.push_history("turn2".to_string(), "Second".to_string());

        state.handle_esc();
        state.handle_esc(); // Open at position 0

        let action = state.handle_enter();
        assert_eq!(
            action,
            BacktrackAction::ConfirmRollback {
                turn_id: "turn1".to_string()
            }
        );
        assert!(!state.is_overlay_open());
        assert!(state.has_pending_rollback());
    }

    #[test]
    fn test_close_overlay() {
        let mut state = BacktrackState::new();
        state.push_history("turn1".to_string(), "Hello".to_string());

        state.handle_esc();
        state.handle_esc();
        assert!(state.is_overlay_open());

        let action = state.handle_close();
        assert_eq!(action, BacktrackAction::CloseOverlay);
        assert!(!state.is_overlay_open());
    }

    #[test]
    fn test_check_timeout() {
        let mut state = BacktrackState::with_timeout(Duration::from_millis(50));
        state.handle_esc();
        assert!(state.is_primed());

        sleep(Duration::from_millis(100));
        state.check_timeout();
        assert!(!state.is_primed());
        assert_eq!(*state.phase(), BacktrackPhase::Idle);
    }

    #[test]
    fn test_no_overlay_with_empty_history() {
        let mut state = BacktrackState::new();
        // No history entries

        state.handle_esc();
        let action = state.handle_esc();
        assert_eq!(action, BacktrackAction::None);
        assert!(!state.is_overlay_open());
    }

    #[test]
    fn test_selected_entry() {
        let mut state = BacktrackState::new();
        state.push_history("turn1".to_string(), "First".to_string());
        state.push_history("turn2".to_string(), "Second".to_string());

        state.handle_esc();
        state.handle_esc();

        let entry = state.selected_entry().unwrap();
        assert_eq!(entry.turn_id, "turn1");
        assert_eq!(entry.user_message, "First");
    }
}
