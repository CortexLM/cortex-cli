//! Provider Picker Widget
//!
//! A floating modal for selecting AI providers and configuring API keys.
//!
//! ## Usage
//!
//! ```ignore
//! use cortex_tui::widgets::{ProviderPicker, ProviderPickerState};
//!
//! let mut state = ProviderPickerState::new();
//! state.load_providers();
//!
//! let widget = ProviderPicker::new(&state);
//! frame.render_widget(widget, area);
//! ```

use crate::providers::config::{PROVIDERS, ProviderInfo};
use cortex_core::style::{
    BORDER, BORDER_FOCUS, CYAN_PRIMARY, GREEN, ORANGE, RED, SURFACE_0, SURFACE_1, TEXT, TEXT_DIM,
    TEXT_MUTED, VOID,
};
use ratatui::prelude::*;
use ratatui::widgets::{
    Block, Borders, Clear, Paragraph, Scrollbar, ScrollbarOrientation, ScrollbarState, Widget,
};

// ============================================================
// PROVIDER ITEM
// ============================================================

/// A provider item for display in the picker.
#[derive(Debug, Clone)]
pub struct ProviderItem {
    /// Provider ID (e.g., "openrouter")
    pub id: String,
    /// Display name (e.g., "OpenRouter")
    pub name: String,
    /// Environment variable name for API key
    pub env_var: String,
    /// Whether API key is configured
    pub is_configured: bool,
    /// Whether this provider requires an API key
    pub requires_key: bool,
    /// Whether this is the current provider
    pub is_current: bool,
}

impl ProviderItem {
    /// Create from a ProviderInfo with current status.
    pub fn from_info(info: &ProviderInfo, current_provider: &str) -> Self {
        let is_configured = if info.requires_key {
            std::env::var(info.env_var).is_ok()
        } else {
            true
        };

        Self {
            id: info.id.to_string(),
            name: info.name.to_string(),
            env_var: info.env_var.to_string(),
            is_configured,
            requires_key: info.requires_key,
            is_current: info.id == current_provider,
        }
    }
}

// ============================================================
// PICKER FOCUS
// ============================================================

/// Focus state within the provider picker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PickerFocus {
    /// Provider list is focused
    #[default]
    List,
    /// API key input is focused
    ApiKeyInput,
}

// ============================================================
// PICKER STATE
// ============================================================

/// State for the provider picker widget.
#[derive(Debug, Clone)]
pub struct ProviderPickerState {
    /// List of providers
    pub providers: Vec<ProviderItem>,
    /// Currently selected index
    pub selected: usize,
    /// Current focus
    pub focus: PickerFocus,
    /// API key input buffer
    pub api_key_input: String,
    /// Whether to show the API key (or mask it)
    pub show_api_key: bool,
    /// Scroll offset for the list
    pub scroll_offset: usize,
    /// Status message to display
    pub status_message: Option<String>,
    /// Whether status is an error
    pub status_is_error: bool,
}

impl Default for ProviderPickerState {
    fn default() -> Self {
        Self::new()
    }
}

impl ProviderPickerState {
    /// Create a new picker state.
    pub fn new() -> Self {
        Self {
            providers: Vec::new(),
            selected: 0,
            focus: PickerFocus::List,
            api_key_input: String::new(),
            show_api_key: false,
            scroll_offset: 0,
            status_message: None,
            status_is_error: false,
        }
    }

    /// Load providers from the system.
    pub fn load_providers(&mut self, current_provider: &str) {
        self.providers = PROVIDERS
            .iter()
            .map(|p| ProviderItem::from_info(p, current_provider))
            .collect();

        // Select the current provider
        if let Some(idx) = self.providers.iter().position(|p| p.is_current) {
            self.selected = idx;
        }
    }

    /// Get the currently selected provider.
    pub fn selected_provider(&self) -> Option<&ProviderItem> {
        self.providers.get(self.selected)
    }

    /// Move selection up.
    pub fn select_prev(&mut self) {
        if self.selected > 0 {
            self.selected -= 1;
            self.ensure_visible();
        }
    }

    /// Move selection down.
    pub fn select_next(&mut self) {
        if self.selected + 1 < self.providers.len() {
            self.selected += 1;
            self.ensure_visible();
        }
    }

    /// Ensure selected item is visible.
    fn ensure_visible(&mut self) {
        let visible_height = 8; // Approximate visible items
        if self.selected < self.scroll_offset {
            self.scroll_offset = self.selected;
        } else if self.selected >= self.scroll_offset + visible_height {
            self.scroll_offset = self.selected.saturating_sub(visible_height - 1);
        }
    }

    /// Toggle focus between list and input.
    pub fn toggle_focus(&mut self) {
        self.focus = match self.focus {
            PickerFocus::List => PickerFocus::ApiKeyInput,
            PickerFocus::ApiKeyInput => PickerFocus::List,
        };
    }

    /// Handle character input for API key.
    pub fn handle_char(&mut self, c: char) {
        if self.focus == PickerFocus::ApiKeyInput {
            self.api_key_input.push(c);
        }
    }

    /// Handle backspace for API key input.
    pub fn handle_backspace(&mut self) {
        if self.focus == PickerFocus::ApiKeyInput {
            self.api_key_input.pop();
        }
    }

    /// Toggle API key visibility.
    pub fn toggle_show_key(&mut self) {
        self.show_api_key = !self.show_api_key;
    }

    /// Set a status message.
    pub fn set_status(&mut self, message: &str, is_error: bool) {
        self.status_message = Some(message.to_string());
        self.status_is_error = is_error;
    }

    /// Clear the status message.
    pub fn clear_status(&mut self) {
        self.status_message = None;
    }

    /// Clear API key input.
    pub fn clear_input(&mut self) {
        self.api_key_input.clear();
    }
}

// ============================================================
// PROVIDER PICKER WIDGET
// ============================================================

/// Provider picker modal widget.
pub struct ProviderPicker<'a> {
    state: &'a ProviderPickerState,
}

impl<'a> ProviderPicker<'a> {
    /// Create a new provider picker widget.
    pub fn new(state: &'a ProviderPickerState) -> Self {
        Self { state }
    }

    /// Calculate the modal area centered in the terminal.
    fn modal_area(&self, area: Rect) -> Rect {
        let width = 70.min(area.width.saturating_sub(4));
        let height = 20.min(area.height.saturating_sub(4));
        let x = (area.width.saturating_sub(width)) / 2;
        let y = (area.height.saturating_sub(height)) / 2;
        Rect::new(x, y, width, height)
    }
}

impl Widget for ProviderPicker<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let modal_area = self.modal_area(area);

        // Clear background
        Clear.render(modal_area, buf);

        // Draw modal background
        for y in modal_area.y..modal_area.bottom() {
            for x in modal_area.x..modal_area.right() {
                buf[(x, y)].set_bg(SURFACE_0);
            }
        }

        // Draw border
        let block = Block::default()
            .title(" Select Provider ")
            .title_style(Style::default().fg(CYAN_PRIMARY).bold())
            .borders(Borders::ALL)
            .border_style(Style::default().fg(BORDER_FOCUS))
            .style(Style::default().bg(SURFACE_0));

        let inner = block.inner(modal_area);
        block.render(modal_area, buf);

        if inner.height < 3 {
            return;
        }

        // Layout: providers list on left, details on right
        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(inner);

        self.render_provider_list(chunks[0], buf);
        self.render_details(chunks[1], buf);
    }
}

impl ProviderPicker<'_> {
    /// Render the provider list.
    fn render_provider_list(&self, area: Rect, buf: &mut Buffer) {
        if area.height < 2 {
            return;
        }

        let list_focused = self.state.focus == PickerFocus::List;

        // Draw list border
        let border_color = if list_focused { BORDER_FOCUS } else { BORDER };
        let block = Block::default()
            .title(" Providers ")
            .title_style(Style::default().fg(TEXT_DIM))
            .borders(Borders::ALL)
            .border_style(Style::default().fg(border_color));

        let list_inner = block.inner(area);
        block.render(area, buf);

        // Draw providers
        let visible_height = list_inner.height as usize;
        let start = self.state.scroll_offset;
        let end = (start + visible_height).min(self.state.providers.len());

        for (i, provider) in self.state.providers[start..end].iter().enumerate() {
            let y = list_inner.y + i as u16;
            if y >= list_inner.bottom() {
                break;
            }

            let is_selected = start + i == self.state.selected;

            // Status indicator
            let status_char = if provider.is_configured { "[+]" } else { "[ ]" };
            let status_color = if provider.is_configured {
                GREEN
            } else {
                TEXT_MUTED
            };

            // Selection highlight
            let (bg, fg) = if is_selected && list_focused {
                (CYAN_PRIMARY, VOID)
            } else if is_selected {
                (SURFACE_1, TEXT)
            } else {
                (SURFACE_0, TEXT)
            };

            // Clear line
            for x in list_inner.x..list_inner.right() {
                buf[(x, y)].set_bg(bg);
            }

            // Draw status
            buf.set_string(
                list_inner.x + 1,
                y,
                status_char,
                Style::default().fg(status_color).bg(bg),
            );

            // Draw name
            let name_style = Style::default().fg(fg).bg(bg);
            let name = if provider.is_current {
                format!("{} *", provider.name)
            } else {
                provider.name.clone()
            };

            let max_name_len = (list_inner.width as usize).saturating_sub(6);
            let display_name = if name.len() > max_name_len {
                format!("{}...", &name[..max_name_len.saturating_sub(3)])
            } else {
                name
            };

            buf.set_string(list_inner.x + 5, y, &display_name, name_style);
        }

        // Scrollbar if needed
        if self.state.providers.len() > visible_height {
            let mut scrollbar_state =
                ScrollbarState::new(self.state.providers.len()).position(self.state.selected);

            Scrollbar::new(ScrollbarOrientation::VerticalRight)
                .begin_symbol(None)
                .end_symbol(None)
                .track_symbol(Some("│"))
                .thumb_symbol("█")
                .render(area, buf, &mut scrollbar_state);
        }
    }

    /// Render the details panel.
    fn render_details(&self, area: Rect, buf: &mut Buffer) {
        if area.height < 2 {
            return;
        }

        let input_focused = self.state.focus == PickerFocus::ApiKeyInput;

        let block = Block::default()
            .title(" Details ")
            .title_style(Style::default().fg(TEXT_DIM))
            .borders(Borders::ALL)
            .border_style(Style::default().fg(BORDER));

        let details_inner = block.inner(area);
        block.render(area, buf);

        let Some(provider) = self.state.selected_provider() else {
            return;
        };

        let mut y = details_inner.y;
        let x = details_inner.x + 1;
        let max_width = details_inner.width.saturating_sub(2) as usize;

        // Provider name
        buf.set_string(
            x,
            y,
            &provider.name,
            Style::default().fg(CYAN_PRIMARY).bold(),
        );
        y += 1;

        // ID
        buf.set_string(
            x,
            y,
            &format!("ID: {}", provider.id),
            Style::default().fg(TEXT_DIM),
        );
        y += 2;

        // Status
        let (status_text, status_color) = if provider.is_configured {
            ("Ready to use", GREEN)
        } else if !provider.requires_key {
            ("No API key required", GREEN)
        } else {
            ("API key required", ORANGE)
        };
        buf.set_string(x, y, status_text, Style::default().fg(status_color));
        y += 2;

        // Environment variable
        if provider.requires_key {
            buf.set_string(
                x,
                y,
                "Environment variable:",
                Style::default().fg(TEXT_MUTED),
            );
            y += 1;
            buf.set_string(x, y, &provider.env_var, Style::default().fg(TEXT));
            y += 2;

            // API key input
            let input_label = if input_focused {
                "> API Key:"
            } else {
                "  API Key:"
            };
            let input_style = if input_focused {
                Style::default().fg(CYAN_PRIMARY)
            } else {
                Style::default().fg(TEXT_DIM)
            };
            buf.set_string(x, y, input_label, input_style);
            y += 1;

            // Input field
            let input_width = max_width.saturating_sub(2);
            let input_bg = if input_focused { SURFACE_1 } else { SURFACE_0 };

            // Draw input background
            for ix in x..(x + input_width as u16).min(details_inner.right()) {
                buf[(ix, y)].set_bg(input_bg);
            }

            // Draw input content
            let display_key = if self.state.api_key_input.is_empty() {
                "Enter API key...".to_string()
            } else if self.state.show_api_key {
                self.state.api_key_input.clone()
            } else {
                "*".repeat(self.state.api_key_input.len().min(20))
            };

            let key_style = if self.state.api_key_input.is_empty() {
                Style::default().fg(TEXT_MUTED).bg(input_bg)
            } else {
                Style::default().fg(TEXT).bg(input_bg)
            };

            let truncated_key = if display_key.len() > input_width {
                format!("{}...", &display_key[..input_width.saturating_sub(3)])
            } else {
                display_key
            };
            buf.set_string(x, y, &truncated_key, key_style);

            // Cursor
            if input_focused {
                let cursor_x = x + self.state.api_key_input.len().min(input_width) as u16;
                if cursor_x < details_inner.right() {
                    buf[(cursor_x, y)].set_bg(CYAN_PRIMARY);
                }
            }
            y += 2;

            // Toggle visibility hint
            buf.set_string(
                x,
                y,
                "[Tab] toggle field  [*] show/hide key",
                Style::default().fg(TEXT_MUTED),
            );
        }

        y = details_inner.bottom().saturating_sub(3);

        // Status message
        if let Some(ref msg) = self.state.status_message {
            let color = if self.state.status_is_error {
                RED
            } else {
                GREEN
            };
            let truncated = if msg.len() > max_width {
                format!("{}...", &msg[..max_width.saturating_sub(3)])
            } else {
                msg.clone()
            };
            buf.set_string(x, y, &truncated, Style::default().fg(color));
        }
        y += 1;

        // Help
        buf.set_string(
            x,
            y,
            "[Enter] select  [Esc] cancel",
            Style::default().fg(TEXT_MUTED),
        );
    }
}

// ============================================================
// TESTS
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_provider_picker_state_new() {
        let state = ProviderPickerState::new();
        assert!(state.providers.is_empty());
        assert_eq!(state.selected, 0);
        assert_eq!(state.focus, PickerFocus::List);
    }

    #[test]
    fn test_provider_picker_state_load() {
        let mut state = ProviderPickerState::new();
        state.load_providers("openrouter");
        assert!(!state.providers.is_empty());
    }

    #[test]
    fn test_provider_picker_state_navigation() {
        let mut state = ProviderPickerState::new();
        state.load_providers("openrouter");

        assert_eq!(state.selected, 0);
        state.select_next();
        assert_eq!(state.selected, 1);
        state.select_prev();
        assert_eq!(state.selected, 0);
        state.select_prev(); // Should stay at 0
        assert_eq!(state.selected, 0);
    }

    #[test]
    fn test_provider_picker_focus_toggle() {
        let mut state = ProviderPickerState::new();
        assert_eq!(state.focus, PickerFocus::List);
        state.toggle_focus();
        assert_eq!(state.focus, PickerFocus::ApiKeyInput);
        state.toggle_focus();
        assert_eq!(state.focus, PickerFocus::List);
    }

    #[test]
    fn test_provider_picker_api_key_input() {
        let mut state = ProviderPickerState::new();
        state.focus = PickerFocus::ApiKeyInput;

        state.handle_char('a');
        state.handle_char('b');
        state.handle_char('c');
        assert_eq!(state.api_key_input, "abc");

        state.handle_backspace();
        assert_eq!(state.api_key_input, "ab");
    }
}
