//! Backtrack System Event Loop Integration.
//!
//! This module provides helpers for integrating the backtrack system with the main
//! TUI event loop. It handles key events, tick updates, and coordinates with the
//! transcript overlay widget.
//!
//! ## Integration Steps
//!
//! 1. Add `BacktrackState` to your `AppState`:
//! ```ignore
//! pub struct AppState {
//!     pub backtrack: BacktrackState,
//!     pub backtrack_overlay: TranscriptOverlayState,
//!     // ... other fields
//! }
//! ```
//!
//! 2. Call `handle_backtrack_key` in your key event handler:
//! ```ignore
//! match key.code {
//!     KeyCode::Esc => {
//!         if let Some(action) = handle_backtrack_key(&mut state.backtrack, key) {
//!             process_backtrack_action(action, state, frame);
//!         }
//!     }
//!     // ... other keys
//! }
//! ```
//!
//! 3. Call `check_backtrack_timeout` in your tick handler:
//! ```ignore
//! fn on_tick(&mut self) {
//!     check_backtrack_timeout(&mut self.backtrack);
//! }
//! ```
//!
//! 4. Render the overlay when needed:
//! ```ignore
//! if state.backtrack.is_overlay_open() {
//!     render_transcript_overlay(&state.backtrack, area, buf, &mut state.backtrack_overlay);
//! }
//! ```

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::{BacktrackAction, BacktrackState};

/// Handle a key event in the context of the backtrack system.
///
/// Returns `Some(action)` if the key was consumed by the backtrack system,
/// `None` if the key should be processed by other handlers.
///
/// # Key Mappings
///
/// - `Esc`: Prime backtrack or step back in overlay
/// - `Enter`: Confirm rollback (only in overlay)
/// - `Left`/`Up`: Step back in overlay
/// - `Right`/`Down`: Step forward in overlay
/// - `q`: Close overlay without action
/// - Any other key: Reset primed state (if primed)
pub fn handle_backtrack_key(
    state: &mut BacktrackState,
    key: KeyEvent,
) -> Option<BacktrackAction> {
    // Don't handle modified keys (Ctrl+, Alt+, etc.)
    if key.modifiers.contains(KeyModifiers::CONTROL)
        || key.modifiers.contains(KeyModifiers::ALT)
    {
        state.handle_other_key();
        return None;
    }

    match key.code {
        KeyCode::Esc => {
            let action = state.handle_esc();
            match action {
                BacktrackAction::None if state.is_primed() => Some(BacktrackAction::None),
                BacktrackAction::None => None,
                _ => Some(action),
            }
        }
        KeyCode::Enter if state.is_overlay_open() => {
            Some(state.handle_enter())
        }
        KeyCode::Left | KeyCode::Up if state.is_overlay_open() => {
            Some(state.handle_esc()) // Step back
        }
        KeyCode::Right | KeyCode::Down if state.is_overlay_open() => {
            Some(state.handle_forward())
        }
        KeyCode::Char('q') if state.is_overlay_open() => {
            Some(state.handle_close())
        }
        _ => {
            state.handle_other_key();
            None
        }
    }
}

/// Check for backtrack timeout and reset if needed.
///
/// Call this on each tick event to ensure the primed state expires
/// after the timeout period.
pub fn check_backtrack_timeout(state: &mut BacktrackState) {
    state.check_timeout();
}

/// Process a backtrack action and apply any necessary state changes.
///
/// This is a helper that can be customized based on your application's needs.
/// The default implementation handles overlay visibility and logging.
///
/// # Returns
///
/// - `Ok(Some(turn_id))` if a rollback was confirmed
/// - `Ok(None)` if no rollback occurred
/// - `Err(e)` if an error occurred
pub fn process_backtrack_action(
    action: BacktrackAction,
    _state: &mut BacktrackState,
) -> Result<Option<String>, BacktrackError> {
    match action {
        BacktrackAction::None => Ok(None),
        BacktrackAction::ShowOverlay => {
            // Overlay will be rendered by the draw phase
            Ok(None)
        }
        BacktrackAction::StepBack => {
            // Position update handled by BacktrackState
            Ok(None)
        }
        BacktrackAction::StepForward => {
            // Position update handled by BacktrackState
            Ok(None)
        }
        BacktrackAction::ConfirmRollback { turn_id } => {
            // Return the turn_id for the caller to handle
            Ok(Some(turn_id))
        }
        BacktrackAction::CloseOverlay => {
            // Overlay will be hidden by the draw phase
            Ok(None)
        }
    }
}

/// Error type for backtrack operations.
#[derive(Debug, Clone)]
pub enum BacktrackError {
    /// The rollback target was not found.
    TurnNotFound(String),
    /// A rollback is already in progress.
    RollbackInProgress,
    /// The session has changed and backtrack is invalid.
    SessionChanged,
}

impl std::fmt::Display for BacktrackError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TurnNotFound(id) => write!(f, "Turn not found: {}", id),
            Self::RollbackInProgress => write!(f, "Rollback already in progress"),
            Self::SessionChanged => write!(f, "Session changed, backtrack invalidated"),
        }
    }
}

impl std::error::Error for BacktrackError {}

/// Extension trait for easy backtrack integration.
pub trait BacktrackIntegration {
    /// Get a mutable reference to the backtrack state.
    fn backtrack_state(&mut self) -> &mut BacktrackState;

    /// Add a turn to the backtrack history.
    fn record_turn(&mut self, turn_id: String, message: String) {
        self.backtrack_state().push_history(turn_id, message);
    }

    /// Handle a confirmed rollback from the engine.
    fn handle_rollback_confirmed(&mut self) {
        self.backtrack_state().complete_rollback();
    }

    /// Handle a rejected rollback from the engine.
    fn handle_rollback_rejected(&mut self) {
        self.backtrack_state().cancel_rollback();
    }

    /// Reset backtrack state (e.g., on session change).
    fn reset_backtrack(&mut self) {
        self.backtrack_state().clear_history();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::KeyEventKind;

    fn make_key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn make_key_with_kind(code: KeyCode, kind: KeyEventKind) -> KeyEvent {
        KeyEvent {
            code,
            modifiers: KeyModifiers::NONE,
            kind,
            state: crossterm::event::KeyEventState::NONE,
        }
    }

    #[test]
    fn test_esc_primes_backtrack() {
        let mut state = BacktrackState::new();
        state.push_history("turn1".to_string(), "Hello".to_string());

        let action = handle_backtrack_key(&mut state, make_key(KeyCode::Esc));
        assert!(matches!(action, Some(BacktrackAction::None)));
        assert!(state.is_primed());
    }

    #[test]
    fn test_double_esc_opens_overlay() {
        let mut state = BacktrackState::new();
        state.push_history("turn1".to_string(), "Hello".to_string());

        handle_backtrack_key(&mut state, make_key(KeyCode::Esc));
        let action = handle_backtrack_key(&mut state, make_key(KeyCode::Esc));

        assert!(matches!(action, Some(BacktrackAction::ShowOverlay)));
        assert!(state.is_overlay_open());
    }

    #[test]
    fn test_enter_confirms_in_overlay() {
        let mut state = BacktrackState::new();
        state.push_history("turn1".to_string(), "Hello".to_string());

        handle_backtrack_key(&mut state, make_key(KeyCode::Esc));
        handle_backtrack_key(&mut state, make_key(KeyCode::Esc));

        let action = handle_backtrack_key(&mut state, make_key(KeyCode::Enter));
        assert!(matches!(
            action,
            Some(BacktrackAction::ConfirmRollback { .. })
        ));
    }

    #[test]
    fn test_q_closes_overlay() {
        let mut state = BacktrackState::new();
        state.push_history("turn1".to_string(), "Hello".to_string());

        handle_backtrack_key(&mut state, make_key(KeyCode::Esc));
        handle_backtrack_key(&mut state, make_key(KeyCode::Esc));

        let action = handle_backtrack_key(&mut state, make_key(KeyCode::Char('q')));
        assert!(matches!(action, Some(BacktrackAction::CloseOverlay)));
        assert!(!state.is_overlay_open());
    }

    #[test]
    fn test_ctrl_modified_keys_ignored() {
        let mut state = BacktrackState::new();
        state.push_history("turn1".to_string(), "Hello".to_string());

        // Prime the state
        handle_backtrack_key(&mut state, make_key(KeyCode::Esc));
        assert!(state.is_primed());

        // Ctrl+Esc should reset primed state and return None
        let ctrl_esc = KeyEvent::new(KeyCode::Esc, KeyModifiers::CONTROL);
        let action = handle_backtrack_key(&mut state, ctrl_esc);
        assert!(action.is_none());
        assert!(!state.is_primed());
    }

    #[test]
    fn test_arrow_keys_in_overlay() {
        let mut state = BacktrackState::new();
        state.push_history("turn1".to_string(), "First".to_string());
        state.push_history("turn2".to_string(), "Second".to_string());

        // Open overlay
        handle_backtrack_key(&mut state, make_key(KeyCode::Esc));
        handle_backtrack_key(&mut state, make_key(KeyCode::Esc));

        // Step back with Left
        let action = handle_backtrack_key(&mut state, make_key(KeyCode::Left));
        assert!(matches!(action, Some(BacktrackAction::StepBack)));

        // Step forward with Right
        let action = handle_backtrack_key(&mut state, make_key(KeyCode::Right));
        assert!(matches!(action, Some(BacktrackAction::StepForward)));
    }
}
