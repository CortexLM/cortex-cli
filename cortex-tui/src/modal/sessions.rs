//! Sessions Modal
//!
//! A modal for managing sessions - listing, resuming, creating new, and deleting.

use std::path::PathBuf;

use chrono::{DateTime, Utc};
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::Widget;

use cortex_core::style::{
    BORDER, CYAN_PRIMARY, SURFACE_0, SURFACE_1, TEXT, TEXT_DIM, TEXT_MUTED, VOID, YELLOW,
};

use crate::widgets::ActionBar;

use super::{CancelBehavior, Modal, ModalAction, ModalResult};

// ============================================================================
// SESSION INFO
// ============================================================================

/// Information about a session for display in the modal.
#[derive(Debug, Clone)]
pub struct SessionInfo {
    /// Path to the session directory.
    pub path: PathBuf,
    /// Session name/title.
    pub name: String,
    /// Model used in the session.
    pub model: String,
    /// When the session was created.
    pub created_at: DateTime<Utc>,
    /// Number of messages in the session.
    pub message_count: usize,
}

impl SessionInfo {
    /// Creates a new SessionInfo.
    pub fn new(
        path: PathBuf,
        name: impl Into<String>,
        model: impl Into<String>,
        created_at: DateTime<Utc>,
        message_count: usize,
    ) -> Self {
        Self {
            path,
            name: name.into(),
            model: model.into(),
            created_at,
            message_count,
        }
    }

    /// Formats the creation time as a relative string (compact form).
    /// Returns "2h ago", "5d ago", etc.
    pub fn relative_time(&self) -> String {
        let now = Utc::now();
        let diff = now.signed_duration_since(self.created_at);

        if diff.num_seconds() < 60 {
            "now".to_string()
        } else if diff.num_minutes() < 60 {
            format!("{}m ago", diff.num_minutes())
        } else if diff.num_hours() < 24 {
            format!("{}h ago", diff.num_hours())
        } else if diff.num_days() < 7 {
            format!("{}d ago", diff.num_days())
        } else if diff.num_weeks() < 4 {
            format!("{}w ago", diff.num_weeks())
        } else {
            self.created_at.format("%b %d").to_string()
        }
    }

    /// Formats the creation time as a relative string (verbose form).
    pub fn format_time(&self) -> String {
        let now = Utc::now();
        let diff = now.signed_duration_since(self.created_at);

        if diff.num_seconds() < 60 {
            "just now".to_string()
        } else if diff.num_minutes() < 60 {
            let mins = diff.num_minutes();
            if mins == 1 {
                "1 minute ago".to_string()
            } else {
                format!("{} minutes ago", mins)
            }
        } else if diff.num_hours() < 24 {
            let hours = diff.num_hours();
            if hours == 1 {
                "1 hour ago".to_string()
            } else {
                format!("{} hours ago", hours)
            }
        } else if diff.num_days() == 1 {
            "yesterday".to_string()
        } else if diff.num_days() < 7 {
            format!("{} days ago", diff.num_days())
        } else if diff.num_weeks() == 1 {
            "1 week ago".to_string()
        } else if diff.num_weeks() < 4 {
            format!("{} weeks ago", diff.num_weeks())
        } else {
            self.created_at.format("%b %d, %Y").to_string()
        }
    }

    /// Gets a short model name for display.
    pub fn short_model(&self) -> &str {
        // Extract the model name after the last '/'
        self.model.rsplit('/').next().unwrap_or(&self.model)
    }
}

// ============================================================================
// SESSION ACTION
// ============================================================================

/// Internal actions that can be performed on a session.
#[derive(Debug, Clone, PartialEq, Eq)]
enum SessionAction {
    /// No action pending.
    None,
    /// Confirm a dangerous action (e.g., delete).
    Confirm(Box<SessionAction>),
    /// Delete the selected session.
    Delete,
}

// ============================================================================
// SESSIONS MODAL
// ============================================================================

/// A modal for managing sessions.
pub struct SessionsModal {
    /// Session information list.
    sessions: Vec<SessionInfo>,
    /// Currently selected index (0 = New Session, 1+ = sessions).
    selected_idx: usize,
    /// Scroll offset for long lists.
    scroll_offset: usize,
    /// Maximum visible items.
    max_visible: usize,
    /// Search query for filtering.
    search_query: String,
    /// Filtered session indices.
    filtered_indices: Vec<usize>,
    /// Current action mode (for confirmations).
    action_mode: SessionAction,
}

impl SessionsModal {
    /// Creates a new sessions modal with the given sessions.
    ///
    /// Sessions are automatically sorted by most recent first.
    /// A "New Session" option is added at the top.
    pub fn new(mut sessions: Vec<SessionInfo>) -> Self {
        // Sort by most recent first
        sessions.sort_by(|a, b| b.created_at.cmp(&a.created_at));

        let max_visible = (sessions.len() + 1).clamp(5, 12);
        let filtered_indices = (0..sessions.len()).collect();

        Self {
            sessions,
            selected_idx: 0,
            scroll_offset: 0,
            max_visible,
            search_query: String::new(),
            filtered_indices,
            action_mode: SessionAction::None,
        }
    }

    /// Gets the actual session index from the selected index.
    /// Returns None if "New Session" is selected (idx 0 maps to None).
    fn selected_session_index(&self) -> Option<usize> {
        if self.selected_idx == 0 {
            None
        } else {
            // selected_idx 1 maps to filtered_indices[0], etc.
            self.filtered_indices.get(self.selected_idx - 1).copied()
        }
    }

    /// Gets the currently selected session info.
    fn selected_session(&self) -> Option<&SessionInfo> {
        self.selected_session_index()
            .and_then(|idx| self.sessions.get(idx))
    }

    /// Checks if "New Session" is currently selected.
    fn is_new_session_selected(&self) -> bool {
        self.selected_idx == 0
    }

    /// Total number of items (New Session + filtered sessions).
    fn total_items(&self) -> usize {
        1 + self.filtered_indices.len()
    }

    /// Move selection up.
    fn move_up(&mut self) {
        if self.total_items() == 0 {
            return;
        }
        if self.selected_idx == 0 {
            self.selected_idx = self.total_items() - 1;
        } else {
            self.selected_idx -= 1;
        }
        self.ensure_visible();
    }

    /// Move selection down.
    fn move_down(&mut self) {
        if self.total_items() == 0 {
            return;
        }
        self.selected_idx = (self.selected_idx + 1) % self.total_items();
        self.ensure_visible();
    }

    /// Ensure the selected item is visible.
    fn ensure_visible(&mut self) {
        // Account for search bar (1 line) + separator after New Session (1 line)
        let effective_max = self.max_visible.saturating_sub(1);
        if self.selected_idx < self.scroll_offset {
            self.scroll_offset = self.selected_idx;
        } else if self.selected_idx >= self.scroll_offset + effective_max {
            self.scroll_offset = self.selected_idx.saturating_sub(effective_max - 1);
        }
    }

    /// Apply search filter.
    fn apply_filter(&mut self) {
        if self.search_query.is_empty() {
            self.filtered_indices = (0..self.sessions.len()).collect();
        } else {
            let query_lower = self.search_query.to_lowercase();
            self.filtered_indices = self
                .sessions
                .iter()
                .enumerate()
                .filter(|(_, s)| s.name.to_lowercase().contains(&query_lower))
                .map(|(i, _)| i)
                .collect();
        }
        // Reset selection to New Session
        self.selected_idx = 0;
        self.scroll_offset = 0;
    }

    /// Build contextual action bar.
    fn build_action_bar(&self) -> ActionBar {
        match &self.action_mode {
            SessionAction::None => {
                let mut bar = ActionBar::new().action('n', "New");

                // Only show Delete if a session is selected (not New Session)
                if self.selected_idx > 0 {
                    bar = bar.danger('d', "Delete");
                }

                bar.with_standard_hints()
            }
            SessionAction::Confirm(_) => ActionBar::new()
                .danger('y', "Yes, Delete")
                .secondary('n', "No, Cancel")
                .hint("", ""),
            SessionAction::Delete => {
                // This state shouldn't be rendered, but handle it gracefully
                ActionBar::new().with_standard_hints()
            }
        }
    }

    /// Render the search bar at the top.
    fn render_search_bar(&self, area: Rect, buf: &mut Buffer) {
        // Background
        for x in area.x..area.right() {
            buf[(x, area.y)].set_bg(SURFACE_1);
        }

        let x = area.x + 2;

        // Search icon
        buf.set_string(x, area.y, ">", Style::default().fg(TEXT_DIM));

        // Search input area
        let bracket_x = x + 3;
        buf.set_string(
            bracket_x,
            area.y,
            "[",
            Style::default().fg(BORDER).bg(SURFACE_1),
        );

        let input_x = bracket_x + 1;
        let max_input_width = (area.width as usize).saturating_sub(8);

        if self.search_query.is_empty() {
            let placeholder = "Search sessions...";
            let display = if placeholder.len() > max_input_width {
                &placeholder[..max_input_width]
            } else {
                placeholder
            };
            buf.set_string(
                input_x,
                area.y,
                display,
                Style::default().fg(TEXT_MUTED).bg(SURFACE_1),
            );
        } else {
            let display = if self.search_query.len() > max_input_width {
                &self.search_query[self.search_query.len() - max_input_width..]
            } else {
                &self.search_query
            };
            buf.set_string(
                input_x,
                area.y,
                display,
                Style::default().fg(TEXT).bg(SURFACE_1),
            );
        }

        // Cursor
        let cursor_x = input_x + self.search_query.len().min(max_input_width) as u16;
        if cursor_x < area.right().saturating_sub(2) {
            buf[(cursor_x, area.y)].set_bg(CYAN_PRIMARY);
            buf[(cursor_x, area.y)].set_fg(VOID);
        }

        // Closing bracket
        let close_x = area.right().saturating_sub(2);
        buf.set_string(
            close_x,
            area.y,
            "]",
            Style::default().fg(BORDER).bg(SURFACE_1),
        );
    }

    /// Render a single session row.
    fn render_session_row(
        &self,
        session: &SessionInfo,
        is_selected: bool,
        area: Rect,
        buf: &mut Buffer,
    ) {
        let (bg, fg, prefix_fg) = if is_selected {
            (CYAN_PRIMARY, VOID, VOID)
        } else {
            (SURFACE_0, TEXT, CYAN_PRIMARY)
        };

        // Clear the row
        for x in area.x..area.right() {
            buf[(x, area.y)].set_bg(bg);
        }

        let mut col = area.x;

        // Selection indicator
        let prefix = if is_selected { ">" } else { " " };
        buf.set_string(col, area.y, prefix, Style::default().fg(prefix_fg).bg(bg));
        col += 2;

        // Session name (left-aligned)
        let name_style = Style::default().fg(fg).bg(bg);

        // Build metadata: "2h ago   15 msgs   claude-opus"
        let time_ago = session.relative_time();
        let msg_count = format!("{} msgs", session.message_count);
        let model = session.short_model();
        let meta = format!("{}   {}   {}", time_ago, msg_count, model);
        let meta_len = meta.len();

        // Calculate max name length
        let available_width = (area.width as usize).saturating_sub(4); // prefix + padding
        let max_name_len = available_width.saturating_sub(meta_len + 3); // 3 for spacing

        let truncated_name = if session.name.len() > max_name_len && max_name_len > 3 {
            format!("{}...", &session.name[..max_name_len.saturating_sub(3)])
        } else {
            session.name.clone()
        };

        buf.set_string(col, area.y, &truncated_name, name_style);

        // Render metadata right-aligned
        let meta_style = if is_selected {
            Style::default().fg(VOID).bg(bg)
        } else {
            Style::default().fg(TEXT_DIM).bg(bg)
        };
        let meta_x = area.right().saturating_sub(meta_len as u16 + 2);
        if meta_x > col + truncated_name.len() as u16 + 1 {
            buf.set_string(meta_x, area.y, &meta, meta_style);
        }
    }

    /// Render the "New Session" row.
    fn render_new_session_row(&self, is_selected: bool, area: Rect, buf: &mut Buffer) {
        let (bg, fg) = if is_selected {
            (CYAN_PRIMARY, VOID)
        } else {
            (SURFACE_0, TEXT)
        };

        // Clear the row
        for x in area.x..area.right() {
            buf[(x, area.y)].set_bg(bg);
        }

        let mut col = area.x;

        // Selection indicator
        let prefix = if is_selected { ">" } else { " " };
        let prefix_fg = if is_selected { VOID } else { CYAN_PRIMARY };
        buf.set_string(col, area.y, prefix, Style::default().fg(prefix_fg).bg(bg));
        col += 2;

        // "+" icon
        let plus_style = if is_selected {
            Style::default()
                .fg(VOID)
                .bg(bg)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default()
                .fg(CYAN_PRIMARY)
                .bg(bg)
                .add_modifier(Modifier::BOLD)
        };
        buf.set_string(col, area.y, "+", plus_style);
        col += 2;

        // "New Session" text
        let text_style = Style::default().fg(fg).bg(bg);
        buf.set_string(col, area.y, "New Session", text_style);
    }

    /// Render the separator line after "New Session".
    fn render_separator(&self, area: Rect, buf: &mut Buffer) {
        let sep = "─".repeat((area.width as usize).saturating_sub(4));
        buf.set_string(
            area.x + 2,
            area.y,
            &sep,
            Style::default().fg(BORDER).bg(SURFACE_0),
        );
    }

    /// Render the session list.
    fn render_list(&self, area: Rect, buf: &mut Buffer) {
        if area.height < 2 || area.width < 10 {
            return;
        }

        // Clear background
        for y in area.y..area.bottom() {
            for x in area.x..area.right() {
                buf[(x, y)].set_bg(SURFACE_0);
            }
        }

        let mut y = area.y;
        let visible_height = area.height as usize;
        let total = self.total_items();

        // Determine visible range
        let start = self.scroll_offset;
        let end = (start + visible_height).min(total);

        for visible_idx in start..end {
            if y >= area.bottom() {
                break;
            }

            let row_area = Rect::new(area.x, y, area.width, 1);

            if visible_idx == 0 {
                // Render "New Session"
                self.render_new_session_row(self.selected_idx == 0, row_area, buf);
                y += 1;

                // Render separator if there are sessions and we have room
                if !self.filtered_indices.is_empty() && y < area.bottom() {
                    let sep_area = Rect::new(area.x, y, area.width, 1);
                    self.render_separator(sep_area, buf);
                    y += 1;
                }
            } else {
                // Render session
                let session_idx = visible_idx - 1;
                if let Some(&actual_idx) = self.filtered_indices.get(session_idx) {
                    if let Some(session) = self.sessions.get(actual_idx) {
                        let is_selected = self.selected_idx == visible_idx;
                        self.render_session_row(session, is_selected, row_area, buf);
                        y += 1;
                    }
                }
            }
        }

        // Empty state
        if self.filtered_indices.is_empty() && !self.search_query.is_empty() {
            let msg = "No matching sessions";
            let msg_x = area.x + (area.width.saturating_sub(msg.len() as u16)) / 2;
            let msg_y = area.y + 2;
            if msg_y < area.bottom() {
                buf.set_string(msg_x, msg_y, msg, Style::default().fg(TEXT_MUTED));
            }
        }
    }

    /// Renders the confirmation dialog.
    fn render_confirmation(&self, area: Rect, buf: &mut Buffer, action: &SessionAction) {
        let session_name = self
            .selected_session()
            .map(|s| s.name.as_str())
            .unwrap_or("Unknown");

        let (title, message, warning) = match action {
            SessionAction::Delete => (
                "Delete Session",
                format!("Delete session \"{}\"?", session_name),
                Some("This action cannot be undone."),
            ),
            _ => ("Confirm", "Proceed?".to_string(), None),
        };

        // Background
        for y in area.y..area.bottom() {
            for x in area.x..area.right() {
                buf[(x, y)].set_bg(SURFACE_0);
            }
        }

        // Title
        let title_style = Style::default()
            .fg(CYAN_PRIMARY)
            .add_modifier(Modifier::BOLD);
        let title_x = area.x + (area.width.saturating_sub(title.len() as u16)) / 2;
        buf.set_string(title_x, area.y + 1, title, title_style);

        // Message
        let msg_style = Style::default().fg(TEXT);
        let msg_x = area.x + (area.width.saturating_sub(message.len() as u16)) / 2;
        buf.set_string(msg_x, area.y + 3, &message, msg_style);

        // Warning (if any)
        if let Some(warn) = warning {
            let warn_style = Style::default().fg(YELLOW).add_modifier(Modifier::ITALIC);
            let warn_x = area.x + (area.width.saturating_sub(warn.len() as u16)) / 2;
            buf.set_string(warn_x, area.y + 4, warn, warn_style);
        }
    }
}

impl Modal for SessionsModal {
    fn title(&self) -> &str {
        "Sessions"
    }

    fn desired_height(&self, max_height: u16, _width: u16) -> u16 {
        // Layout: search bar (1) + New Session (1) + separator (1) + sessions + action bar (1) + padding
        let session_count = self.filtered_indices.len();
        let separator_height = if session_count > 0 { 1 } else { 0 };
        let content_height = 1 + 1 + separator_height + session_count as u16 + 1 + 1;
        let min_height = 6;
        let max_desired = 16;
        content_height
            .clamp(min_height, max_desired)
            .min(max_height)
    }

    fn render(&self, area: Rect, buf: &mut Buffer) {
        if area.height < 4 || area.width < 20 {
            return;
        }

        // Check if we're in confirmation mode
        if let SessionAction::Confirm(action) = &self.action_mode {
            // Render confirmation with action bar
            let content_area = Rect::new(area.x, area.y, area.width, area.height.saturating_sub(1));
            let action_bar_area = Rect::new(area.x, area.bottom().saturating_sub(1), area.width, 1);

            self.render_confirmation(content_area, buf, action);

            // Render action bar
            let action_bar = self.build_action_bar();
            (&action_bar).render(action_bar_area, buf);
            return;
        }

        // Layout:
        // [Search bar]        (1 line)
        // [Session list]      (remaining - 1)
        // [Action bar]        (1 line)

        let search_area = Rect::new(area.x, area.y, area.width, 1);
        let action_bar_area = Rect::new(area.x, area.bottom().saturating_sub(1), area.width, 1);
        let list_area = Rect::new(
            area.x,
            area.y + 1,
            area.width,
            area.height.saturating_sub(2),
        );

        // Render search bar
        self.render_search_bar(search_area, buf);

        // Render session list
        self.render_list(list_area, buf);

        // Render action bar
        let action_bar = self.build_action_bar();
        (&action_bar).render(action_bar_area, buf);
    }

    fn handle_key(&mut self, key: KeyEvent) -> ModalResult {
        // Handle confirmation mode
        if let SessionAction::Confirm(action) =
            std::mem::replace(&mut self.action_mode, SessionAction::None)
        {
            match key.code {
                KeyCode::Char('y') | KeyCode::Char('Y') => {
                    // Execute the confirmed action
                    if let SessionAction::Delete = *action {
                        if let Some(session) = self.selected_session() {
                            return ModalResult::Action(ModalAction::DeleteSession(
                                session.path.clone(),
                            ));
                        }
                    }
                    return ModalResult::Continue;
                }
                KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                    self.action_mode = SessionAction::None;
                    return ModalResult::Continue;
                }
                _ => {
                    // Keep confirmation mode active
                    self.action_mode = SessionAction::Confirm(action);
                    return ModalResult::Continue;
                }
            }
        }

        // Normal mode key handling
        match key.code {
            // Navigation
            KeyCode::Up => {
                self.move_up();
            }
            KeyCode::Down => {
                self.move_down();
            }
            KeyCode::Char('k')
                if key
                    .modifiers
                    .contains(crossterm::event::KeyModifiers::CONTROL) =>
            {
                self.move_up();
            }
            KeyCode::Char('j')
                if key
                    .modifiers
                    .contains(crossterm::event::KeyModifiers::CONTROL) =>
            {
                self.move_down();
            }

            // Select/Enter
            KeyCode::Enter => {
                if self.is_new_session_selected() {
                    return ModalResult::Action(ModalAction::NewSession);
                } else if let Some(session) = self.selected_session() {
                    return ModalResult::Action(ModalAction::SelectSession(session.path.clone()));
                }
            }

            // New session shortcut
            KeyCode::Char('n') if self.search_query.is_empty() => {
                return ModalResult::Action(ModalAction::NewSession);
            }

            // Delete session (with confirmation)
            KeyCode::Char('d') if self.search_query.is_empty() => {
                if self.selected_session().is_some() {
                    self.action_mode = SessionAction::Confirm(Box::new(SessionAction::Delete));
                    return ModalResult::Continue;
                }
            }
            KeyCode::Delete => {
                if self.selected_session().is_some() {
                    self.action_mode = SessionAction::Confirm(Box::new(SessionAction::Delete));
                    return ModalResult::Continue;
                }
            }

            // Close modal
            KeyCode::Esc => {
                if !self.search_query.is_empty() {
                    self.search_query.clear();
                    self.apply_filter();
                    return ModalResult::Continue;
                }
                return ModalResult::Close;
            }

            // Search input
            KeyCode::Char(c) => {
                self.search_query.push(c);
                self.apply_filter();
            }
            KeyCode::Backspace => {
                self.search_query.pop();
                self.apply_filter();
            }

            // Clear search
            KeyCode::Char('u')
                if key
                    .modifiers
                    .contains(crossterm::event::KeyModifiers::CONTROL) =>
            {
                self.search_query.clear();
                self.apply_filter();
            }

            _ => {}
        }

        ModalResult::Continue
    }

    fn key_hints(&self) -> Vec<(&'static str, &'static str)> {
        // ActionBar handles hints now, but keep this for compatibility
        vec![]
    }

    fn on_cancel(&mut self) -> CancelBehavior {
        if matches!(self.action_mode, SessionAction::Confirm(_)) {
            self.action_mode = SessionAction::None;
            CancelBehavior::Handled
        } else if !self.search_query.is_empty() {
            self.search_query.clear();
            self.apply_filter();
            CancelBehavior::Handled
        } else {
            CancelBehavior::Close
        }
    }

    fn is_searchable(&self) -> bool {
        true
    }

    fn search_placeholder(&self) -> Option<&str> {
        Some("Search sessions...")
    }
}

// ============================================================================
// TESTS
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    fn create_test_sessions() -> Vec<SessionInfo> {
        let now = Utc::now();
        vec![
            SessionInfo::new(
                PathBuf::from("/sessions/session1"),
                "First Session",
                "anthropic/claude-sonnet-4-20250514",
                now - Duration::hours(2),
                5,
            ),
            SessionInfo::new(
                PathBuf::from("/sessions/session2"),
                "Second Session",
                "openai/gpt-4",
                now - Duration::days(1),
                10,
            ),
            SessionInfo::new(
                PathBuf::from("/sessions/session3"),
                "Third Session",
                "anthropic/claude-opus-4-20250514",
                now - Duration::minutes(30),
                3,
            ),
        ]
    }

    #[test]
    fn test_sessions_modal_creation() {
        let sessions = create_test_sessions();
        let modal = SessionsModal::new(sessions);

        assert_eq!(modal.title(), "Sessions");
        assert_eq!(modal.sessions.len(), 3);
        // Sessions should be sorted by most recent first
        assert_eq!(modal.sessions[0].name, "Third Session");
        assert_eq!(modal.sessions[1].name, "First Session");
        assert_eq!(modal.sessions[2].name, "Second Session");
    }

    #[test]
    fn test_new_session_at_top() {
        let sessions = create_test_sessions();
        let modal = SessionsModal::new(sessions);

        // Total items: New Session + 3 sessions = 4
        assert_eq!(modal.total_items(), 4);

        // Initially "New Session" should be selected (index 0)
        assert!(modal.is_new_session_selected());
        assert_eq!(modal.selected_idx, 0);
    }

    #[test]
    fn test_session_info_format_time() {
        let now = Utc::now();

        let recent = SessionInfo::new(
            PathBuf::from("/test"),
            "Test",
            "model",
            now - Duration::seconds(30),
            0,
        );
        assert_eq!(recent.format_time(), "just now");

        let minutes_ago = SessionInfo::new(
            PathBuf::from("/test"),
            "Test",
            "model",
            now - Duration::minutes(5),
            0,
        );
        assert_eq!(minutes_ago.format_time(), "5 minutes ago");

        let hours_ago = SessionInfo::new(
            PathBuf::from("/test"),
            "Test",
            "model",
            now - Duration::hours(3),
            0,
        );
        assert_eq!(hours_ago.format_time(), "3 hours ago");

        let yesterday = SessionInfo::new(
            PathBuf::from("/test"),
            "Test",
            "model",
            now - Duration::days(1),
            0,
        );
        assert_eq!(yesterday.format_time(), "yesterday");
    }

    #[test]
    fn test_session_info_relative_time() {
        let now = Utc::now();

        let recent = SessionInfo::new(
            PathBuf::from("/test"),
            "Test",
            "model",
            now - Duration::seconds(30),
            0,
        );
        assert_eq!(recent.relative_time(), "now");

        let minutes_ago = SessionInfo::new(
            PathBuf::from("/test"),
            "Test",
            "model",
            now - Duration::minutes(5),
            0,
        );
        assert_eq!(minutes_ago.relative_time(), "5m ago");

        let hours_ago = SessionInfo::new(
            PathBuf::from("/test"),
            "Test",
            "model",
            now - Duration::hours(3),
            0,
        );
        assert_eq!(hours_ago.relative_time(), "3h ago");

        let days_ago = SessionInfo::new(
            PathBuf::from("/test"),
            "Test",
            "model",
            now - Duration::days(2),
            0,
        );
        assert_eq!(days_ago.relative_time(), "2d ago");
    }

    #[test]
    fn test_short_model() {
        let session = SessionInfo::new(
            PathBuf::from("/test"),
            "Test",
            "anthropic/claude-sonnet-4-20250514",
            Utc::now(),
            0,
        );
        assert_eq!(session.short_model(), "claude-sonnet-4-20250514");

        let simple = SessionInfo::new(PathBuf::from("/test"), "Test", "gpt-4", Utc::now(), 0);
        assert_eq!(simple.short_model(), "gpt-4");
    }

    #[test]
    fn test_is_searchable() {
        let sessions = create_test_sessions();
        let modal = SessionsModal::new(sessions);
        assert!(modal.is_searchable());
    }

    #[test]
    fn test_desired_height() {
        let sessions = create_test_sessions();
        let modal = SessionsModal::new(sessions);

        let height = modal.desired_height(20, 80);
        assert!(height >= 6);
        assert!(height <= 16);
    }

    #[test]
    fn test_empty_sessions() {
        let modal = SessionsModal::new(vec![]);
        // Should still have 1 item: "New Session"
        assert_eq!(modal.total_items(), 1);
        assert_eq!(modal.sessions.len(), 0);
        assert_eq!(modal.desired_height(20, 80), 6); // Minimum height
    }

    #[test]
    fn test_selected_session_returns_none_for_new_session() {
        let sessions = create_test_sessions();
        let modal = SessionsModal::new(sessions);

        // When "New Session" (index 0) is selected, selected_session should return None
        assert!(modal.is_new_session_selected());
        assert!(modal.selected_session().is_none());
    }

    #[test]
    fn test_navigation() {
        let sessions = create_test_sessions();
        let mut modal = SessionsModal::new(sessions);

        // Start at New Session (index 0)
        assert_eq!(modal.selected_idx, 0);
        assert!(modal.is_new_session_selected());

        // Move down to first session
        modal.move_down();
        assert_eq!(modal.selected_idx, 1);
        assert!(!modal.is_new_session_selected());
        assert!(modal.selected_session().is_some());

        // Move up back to New Session
        modal.move_up();
        assert_eq!(modal.selected_idx, 0);
        assert!(modal.is_new_session_selected());

        // Wrap around from top
        modal.move_up();
        assert_eq!(modal.selected_idx, 3); // Last item (3 sessions + New Session - 1)
    }

    #[test]
    fn test_search_filter() {
        let sessions = create_test_sessions();
        let mut modal = SessionsModal::new(sessions);

        // Initially all sessions visible
        assert_eq!(modal.filtered_indices.len(), 3);

        // Search for "First"
        modal.search_query = "First".to_string();
        modal.apply_filter();
        assert_eq!(modal.filtered_indices.len(), 1);

        // Clear search
        modal.search_query.clear();
        modal.apply_filter();
        assert_eq!(modal.filtered_indices.len(), 3);
    }

    #[test]
    fn test_action_bar_contextual() {
        let sessions = create_test_sessions();
        let mut modal = SessionsModal::new(sessions);

        // At New Session - no Delete action
        let bar = modal.build_action_bar();
        // ActionBar doesn't expose actions directly, but we can verify it builds

        // Move to a session - Delete should be available
        modal.move_down();
        let _bar = modal.build_action_bar();

        // In confirmation mode - different actions
        modal.action_mode = SessionAction::Confirm(Box::new(SessionAction::Delete));
        let _bar = modal.build_action_bar();
    }
}
