//! Alert Modals for Provider Configuration
//!
//! Provides interactive alerts when a provider is not configured,
//! allowing users to configure API keys or switch providers.

use super::{CancelBehavior, Modal, ModalAction, ModalResult};
use crate::widgets::ActionBar;
use cortex_core::style::{
    BORDER, CYAN_PRIMARY, ERROR, SURFACE_1, TEXT, TEXT_DIM, TEXT_MUTED, VOID, WARNING,
};
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph, Widget},
};

// ============================================================================
// PROVIDER ALERT MODAL
// ============================================================================

/// Alert shown when a provider is not configured
pub struct ProviderAlertModal {
    provider_id: String,
    provider_name: String,
    env_var: String,
    selected_option: usize, // 0=Configure, 1=Switch, 2=Cancel
}

impl ProviderAlertModal {
    pub fn new(
        provider_id: impl Into<String>,
        provider_name: impl Into<String>,
        env_var: impl Into<String>,
    ) -> Self {
        Self {
            provider_id: provider_id.into(),
            provider_name: provider_name.into(),
            env_var: env_var.into(),
            selected_option: 0,
        }
    }

    fn options(&self) -> [(&'static str, &'static str, char); 3] {
        [
            ("Configure API Key", "Enter your API key now", 'c'),
            ("Switch Provider", "Use a different provider", 's'),
            ("Cancel", "Return to session", ' '),
        ]
    }
}

impl Modal for ProviderAlertModal {
    fn title(&self) -> &str {
        "Provider Not Configured"
    }

    fn desired_height(&self, _max_height: u16, _width: u16) -> u16 {
        14 // Fixed height for alert
    }

    fn render(&self, area: Rect, buf: &mut Buffer) {
        // Clear and draw border
        Clear.render(area, buf);

        let block = Block::default()
            .title(" Provider Not Configured ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(WARNING))
            .style(Style::default().bg(SURFACE_1));

        let inner = block.inner(area);
        block.render(area, buf);

        if inner.height < 8 || inner.width < 40 {
            return;
        }

        // Layout: message area + options + action bar
        let chunks = Layout::vertical([
            Constraint::Length(5), // Message
            Constraint::Length(1), // Spacer
            Constraint::Min(3),    // Options
            Constraint::Length(1), // Action bar
        ])
        .split(inner);

        // Message
        let msg1 = format!("Provider '{}' is not configured.", self.provider_name);
        let msg2 = "To use this provider, you need to set an API key.";
        let msg3 = format!("Environment variable: {}", self.env_var);

        buf.set_string(
            chunks[0].x + 2,
            chunks[0].y,
            &msg1,
            Style::default().fg(TEXT),
        );
        buf.set_string(
            chunks[0].x + 2,
            chunks[0].y + 2,
            msg2,
            Style::default().fg(TEXT_DIM),
        );
        buf.set_string(
            chunks[0].x + 2,
            chunks[0].y + 3,
            &msg3,
            Style::default().fg(TEXT_MUTED),
        );

        // Options
        let options = self.options();
        for (i, (label, desc, key)) in options.iter().enumerate() {
            let y = chunks[2].y + i as u16;
            let is_selected = i == self.selected_option;

            let prefix = if is_selected { ">" } else { " " };
            let key_str = if *key != ' ' {
                format!("[{}] ", key.to_ascii_uppercase())
            } else {
                "    ".to_string()
            };

            let bg = if is_selected { CYAN_PRIMARY } else { SURFACE_1 };
            let fg = if is_selected { VOID } else { TEXT };

            // Selection indicator
            buf.set_string(
                chunks[2].x + 2,
                y,
                prefix,
                Style::default().fg(CYAN_PRIMARY),
            );

            // Key hint
            buf.set_string(
                chunks[2].x + 4,
                y,
                &key_str,
                Style::default()
                    .fg(if is_selected { fg } else { CYAN_PRIMARY })
                    .bg(bg),
            );

            // Label
            buf.set_string(chunks[2].x + 8, y, *label, Style::default().fg(fg).bg(bg));
        }

        // Action bar
        let bar = ActionBar::new()
            .hint("Up/Dn", "navigate")
            .hint("Enter", "select")
            .hint("Esc", "cancel");
        bar.render(chunks[3], buf);
    }

    fn handle_key(&mut self, key: KeyEvent) -> ModalResult {
        match key.code {
            KeyCode::Up => {
                self.selected_option = self.selected_option.saturating_sub(1);
                ModalResult::Continue
            }
            KeyCode::Down => {
                self.selected_option = (self.selected_option + 1).min(2);
                ModalResult::Continue
            }
            KeyCode::Char('c') | KeyCode::Char('C') => {
                // Open API key form
                let form =
                    ApiKeyFormModal::new(self.provider_id.clone(), self.provider_name.clone());
                ModalResult::Replace(Box::new(form))
            }
            KeyCode::Char('s') | KeyCode::Char('S') => {
                // Switch provider - close this and open provider picker
                ModalResult::Action(ModalAction::Custom("open_provider_picker".to_string()))
            }
            KeyCode::Enter => match self.selected_option {
                0 => {
                    let form =
                        ApiKeyFormModal::new(self.provider_id.clone(), self.provider_name.clone());
                    ModalResult::Replace(Box::new(form))
                }
                1 => ModalResult::Action(ModalAction::Custom("open_provider_picker".to_string())),
                _ => ModalResult::Close,
            },
            KeyCode::Esc => ModalResult::Close,
            _ => ModalResult::Continue,
        }
    }

    fn key_hints(&self) -> Vec<(&'static str, &'static str)> {
        vec![
            ("Up/Dn", "navigate"),
            ("Enter", "select"),
            ("C", "configure"),
            ("S", "switch"),
            ("Esc", "cancel"),
        ]
    }
}

// ============================================================================
// API KEY FORM MODAL
// ============================================================================

/// Form for entering an API key
pub struct ApiKeyFormModal {
    provider_id: String,
    provider_name: String,
    api_key: String,
}

impl ApiKeyFormModal {
    pub fn new(provider_id: impl Into<String>, provider_name: impl Into<String>) -> Self {
        Self {
            provider_id: provider_id.into(),
            provider_name: provider_name.into(),
            api_key: String::new(),
        }
    }
}

impl Modal for ApiKeyFormModal {
    fn title(&self) -> &str {
        "Configure Provider"
    }

    fn desired_height(&self, _max_height: u16, _width: u16) -> u16 {
        10
    }

    fn render(&self, area: Rect, buf: &mut Buffer) {
        Clear.render(area, buf);

        let title = format!(" Configure {} ", self.provider_name);
        let block = Block::default()
            .title(title)
            .borders(Borders::ALL)
            .border_style(Style::default().fg(CYAN_PRIMARY))
            .style(Style::default().bg(SURFACE_1));

        let inner = block.inner(area);
        block.render(area, buf);

        if inner.height < 5 {
            return;
        }

        let chunks = Layout::vertical([
            Constraint::Length(1), // Label
            Constraint::Length(1), // Input
            Constraint::Length(1), // Spacer
            Constraint::Length(1), // Help text
            Constraint::Min(1),    // Action bar
        ])
        .split(inner);

        // Label
        buf.set_string(
            chunks[0].x + 2,
            chunks[0].y,
            "API Key:",
            Style::default().fg(TEXT_DIM),
        );

        // Input field (masked)
        let display = if self.api_key.is_empty() {
            "Enter your API key...".to_string()
        } else {
            "*".repeat(self.api_key.len().min(40))
        };
        let input_style = if self.api_key.is_empty() {
            Style::default().fg(TEXT_MUTED)
        } else {
            Style::default().fg(TEXT)
        };
        buf.set_string(
            chunks[1].x + 2,
            chunks[1].y,
            &format!("[{}]", display),
            input_style,
        );

        // Help text
        buf.set_string(
            chunks[3].x + 2,
            chunks[3].y,
            "The key will be saved to ~/.config/cortex/config.toml",
            Style::default().fg(TEXT_MUTED),
        );

        // Action bar
        let bar = ActionBar::new()
            .action('s', "Save")
            .secondary(' ', "")
            .hint("Esc", "cancel");
        bar.render(chunks[4], buf);
    }

    fn handle_key(&mut self, key: KeyEvent) -> ModalResult {
        match key.code {
            KeyCode::Char(c)
                if !key
                    .modifiers
                    .contains(crossterm::event::KeyModifiers::CONTROL) =>
            {
                self.api_key.push(c);
                ModalResult::Continue
            }
            KeyCode::Backspace => {
                self.api_key.pop();
                ModalResult::Continue
            }
            KeyCode::Enter | KeyCode::Char('s') | KeyCode::Char('S')
                if key.code == KeyCode::Enter || !self.api_key.is_empty() =>
            {
                if !self.api_key.is_empty() {
                    ModalResult::Action(ModalAction::SaveApiKey {
                        provider: self.provider_id.clone(),
                        api_key: self.api_key.clone(),
                    })
                } else {
                    ModalResult::Continue
                }
            }
            KeyCode::Esc => ModalResult::Close,
            _ => ModalResult::Continue,
        }
    }

    fn key_hints(&self) -> Vec<(&'static str, &'static str)> {
        vec![("Enter/S", "save"), ("Esc", "cancel")]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_provider_alert_creation() {
        let alert = ProviderAlertModal::new("openrouter", "OpenRouter", "OPENROUTER_API_KEY");
        assert_eq!(alert.provider_id, "openrouter");
        assert_eq!(alert.selected_option, 0);
    }

    #[test]
    fn test_api_key_form_creation() {
        let form = ApiKeyFormModal::new("anthropic", "Anthropic");
        assert_eq!(form.provider_id, "anthropic");
        assert!(form.api_key.is_empty());
    }

    #[test]
    fn test_navigation() {
        let mut alert = ProviderAlertModal::new("test", "Test", "TEST_KEY");

        // Navigate down
        alert.handle_key(KeyEvent::from(KeyCode::Down));
        assert_eq!(alert.selected_option, 1);

        alert.handle_key(KeyEvent::from(KeyCode::Down));
        assert_eq!(alert.selected_option, 2);

        // Don't go past last option
        alert.handle_key(KeyEvent::from(KeyCode::Down));
        assert_eq!(alert.selected_option, 2);

        // Navigate up
        alert.handle_key(KeyEvent::from(KeyCode::Up));
        assert_eq!(alert.selected_option, 1);
    }
}
