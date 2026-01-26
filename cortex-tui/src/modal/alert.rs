//! Alert Modals for Authentication
//!
//! Provides interactive alerts when authentication is required,
//! guiding users to authenticate via `cortex login`.

use super::{CancelBehavior, Modal, ModalAction, ModalResult};
use crate::ui::text_utils::truncate_with_ellipsis;
use crate::widgets::ActionBar;
use cortex_core::style::{CYAN_PRIMARY, SURFACE_1, TEXT, TEXT_DIM, TEXT_MUTED, VOID, WARNING};
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    style::Style,
    widgets::{Block, Borders, Clear, Widget},
};

// ============================================================================
// AUTHENTICATION ALERT MODAL
// ============================================================================

/// Alert shown when authentication is required
pub struct AuthAlertModal {
    selected_option: usize, // 0=OK, 1=Cancel
}

impl Default for AuthAlertModal {
    fn default() -> Self {
        Self::new()
    }
}

impl AuthAlertModal {
    pub fn new() -> Self {
        Self { selected_option: 0 }
    }
}

impl Modal for AuthAlertModal {
    fn title(&self) -> &str {
        "Authentication Required"
    }

    fn desired_height(&self, _max_height: u16, _width: u16) -> u16 {
        10 // Fixed height for alert
    }

    fn render(&self, area: Rect, buf: &mut Buffer) {
        // Clear and draw border
        Clear.render(area, buf);

        let block = Block::default()
            .title(" Authentication Required ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(WARNING))
            .style(Style::default().bg(SURFACE_1));

        let inner = block.inner(area);
        block.render(area, buf);

        // Too small to render anything meaningful
        if inner.height < 4 || inner.width < 20 {
            return;
        }

        // Minimal fallback for narrow terminals
        if inner.height < 6 || inner.width < 40 {
            let msg =
                truncate_with_ellipsis("Auth Required", inner.width.saturating_sub(2) as usize);
            buf.set_string(inner.x + 1, inner.y + 1, &msg, Style::default().fg(WARNING));
            return;
        }

        // Layout: message area + action bar
        let chunks = Layout::vertical([
            Constraint::Length(4), // Message
            Constraint::Length(1), // Spacer
            Constraint::Min(1),    // Options
            Constraint::Length(1), // Action bar
        ])
        .split(inner);

        // Message - truncate if needed
        let max_msg_width = inner.width.saturating_sub(4) as usize;
        let msg1 =
            truncate_with_ellipsis("Please run `cortex login` to authenticate.", max_msg_width);
        let msg2 = truncate_with_ellipsis(
            "This will open your browser to complete authentication.",
            max_msg_width,
        );

        buf.set_string(
            chunks[0].x + 2,
            chunks[0].y,
            &msg1,
            Style::default().fg(TEXT),
        );
        buf.set_string(
            chunks[0].x + 2,
            chunks[0].y + 2,
            &msg2,
            Style::default().fg(TEXT_DIM),
        );

        // Options
        let options = [("OK", 0), ("Cancel", 1)];
        for (label, idx) in options.iter() {
            let y = chunks[2].y;
            let x_offset = if *idx == 0 { 2 } else { 12 };
            let is_selected = *idx == self.selected_option;

            let prefix = if is_selected { ">" } else { " " };
            let bg = if is_selected { CYAN_PRIMARY } else { SURFACE_1 };
            let fg = if is_selected { VOID } else { TEXT };

            buf.set_string(
                chunks[2].x + x_offset,
                y,
                prefix,
                Style::default().fg(CYAN_PRIMARY),
            );
            buf.set_string(
                chunks[2].x + x_offset + 2,
                y,
                *label,
                Style::default().fg(fg).bg(bg),
            );
        }

        // Action bar
        let bar = ActionBar::new()
            .hint("←/→", "navigate")
            .hint("Enter", "select")
            .hint("Esc", "cancel");
        bar.render(chunks[3], buf);
    }

    fn handle_key(&mut self, key: KeyEvent) -> ModalResult {
        match key.code {
            KeyCode::Left => {
                self.selected_option = 0;
                ModalResult::Continue
            }
            KeyCode::Right => {
                self.selected_option = 1;
                ModalResult::Continue
            }
            KeyCode::Enter => {
                if self.selected_option == 0 {
                    ModalResult::Action(ModalAction::Custom("run_cortex_login".to_string()))
                } else {
                    ModalResult::Close
                }
            }
            KeyCode::Esc => ModalResult::Close,
            _ => ModalResult::Continue,
        }
    }

    fn key_hints(&self) -> Vec<(&'static str, &'static str)> {
        vec![("←/→", "navigate"), ("Enter", "select"), ("Esc", "cancel")]
    }
}

// Legacy alias for backward compatibility
pub type ProviderAlertModal = AuthAlertModal;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_auth_alert_creation() {
        let alert = AuthAlertModal::new();
        assert_eq!(alert.selected_option, 0);
        assert_eq!(alert.title(), "Authentication Required");
    }

    #[test]
    fn test_auth_alert_default() {
        let alert = AuthAlertModal::default();
        assert_eq!(alert.selected_option, 0);
    }

    #[test]
    fn test_navigation() {
        let mut alert = AuthAlertModal::new();

        // Navigate right
        alert.handle_key(KeyEvent::from(KeyCode::Right));
        assert_eq!(alert.selected_option, 1);

        // Navigate left
        alert.handle_key(KeyEvent::from(KeyCode::Left));
        assert_eq!(alert.selected_option, 0);
    }

    #[test]
    fn test_escape_closes() {
        let mut alert = AuthAlertModal::new();
        let result = alert.handle_key(KeyEvent::from(KeyCode::Esc));
        assert!(matches!(result, ModalResult::Close));
    }

    #[test]
    fn test_enter_on_ok_triggers_login() {
        let mut alert = AuthAlertModal::new();
        assert_eq!(alert.selected_option, 0); // OK is selected by default
        let result = alert.handle_key(KeyEvent::from(KeyCode::Enter));
        assert!(matches!(
            result,
            ModalResult::Action(ModalAction::Custom(ref s)) if s == "run_cortex_login"
        ));
    }

    #[test]
    fn test_enter_on_cancel_closes() {
        let mut alert = AuthAlertModal::new();
        alert.handle_key(KeyEvent::from(KeyCode::Right)); // Select Cancel
        assert_eq!(alert.selected_option, 1);
        let result = alert.handle_key(KeyEvent::from(KeyCode::Enter));
        assert!(matches!(result, ModalResult::Close));
    }
}
