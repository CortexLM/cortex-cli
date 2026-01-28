//! Command Palette Widget
//!
//! A VS Code-style command palette (Ctrl+P) for quick access to commands,
//! files, and sessions with fuzzy search.
//!
//! ## Usage
//!
//! ```ignore
//! use cortex_tui::widgets::{CommandPalette, CommandPaletteState};
//!
//! let mut state = CommandPaletteState::new();
//! state.load_commands(&registry);
//!
//! // In render loop:
//! let widget = CommandPalette::new(&state);
//! frame.render_widget(widget, area);
//! ```

use crate::app::SessionSummary;
use crate::commands::{CommandCategory, CommandRegistry};
use cortex_core::style::{
    BORDER, BORDER_FOCUS, CYAN_PRIMARY, SKY_BLUE, SURFACE_0, SURFACE_2, TEXT, TEXT_DIM, TEXT_MUTED,
    VOID,
};
use ratatui::prelude::*;
use ratatui::widgets::Widget;

// ============================================================
// RECENT TYPE
// ============================================================

/// Type of recent item for categorization.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecentType {
    /// A recently used command
    Command,
    /// A recently opened file
    File,
    /// A recently accessed session
    Session,
}

// ============================================================
// PALETTE ITEM
// ============================================================

/// An item that can appear in the command palette.
#[derive(Debug, Clone)]
pub enum PaletteItem {
    /// A slash command
    Command {
        /// Command name (without /)
        name: String,
        /// Short description
        description: String,
        /// Keyboard shortcut, if any
        shortcut: Option<String>,
        /// Command category
        category: CommandCategory,
    },
    /// A file path
    File {
        /// File path
        path: String,
        /// Optional line number to jump to
        line: Option<usize>,
    },
    /// A session
    Session {
        /// Session ID
        id: String,
        /// Session title
        title: String,
        /// Relative time (e.g., "2h ago")
        relative_time: String,
    },
    /// A recent item
    Recent {
        /// Display text
        text: String,
        /// Type of recent item
        item_type: RecentType,
    },
}

impl PaletteItem {
    /// Returns the main display text for this item.
    pub fn display_text(&self) -> &str {
        match self {
            PaletteItem::Command { name, .. } => name,
            PaletteItem::File { path, .. } => path,
            PaletteItem::Session { title, .. } => title,
            PaletteItem::Recent { text, .. } => text,
        }
    }

    /// Returns optional detail/description text.
    pub fn detail_text(&self) -> Option<&str> {
        match self {
            PaletteItem::Command { description, .. } => Some(description),
            PaletteItem::File { .. } => None,
            PaletteItem::Session { relative_time, .. } => Some(relative_time),
            PaletteItem::Recent { .. } => None,
        }
    }

    /// Returns the keyboard shortcut if any.
    pub fn shortcut(&self) -> Option<&str> {
        match self {
            PaletteItem::Command { shortcut, .. } => shortcut.as_deref(),
            _ => None,
        }
    }

    /// Returns the category name for grouping.
    pub fn category_name(&self) -> &str {
        match self {
            PaletteItem::Command { category, .. } => category.name(),
            PaletteItem::File { .. } => "Files",
            PaletteItem::Session { .. } => "Sessions",
            PaletteItem::Recent { .. } => "Recent",
        }
    }

    /// Returns the display prefix for this item type.
    pub fn prefix(&self) -> &str {
        match self {
            PaletteItem::Command { .. } => "/",
            PaletteItem::File { .. } => "",
            PaletteItem::Session { .. } => "[s]",
            PaletteItem::Recent { item_type, .. } => match item_type {
                RecentType::Command => "/",
                RecentType::File => "",
                RecentType::Session => "[s]",
            },
        }
    }

    /// Returns a sort key for ordering items (lower = higher priority).
    pub fn sort_key(&self) -> u8 {
        match self {
            PaletteItem::Recent { .. } => 0,
            PaletteItem::Command { .. } => 1,
            PaletteItem::Session { .. } => 2,
            PaletteItem::File { .. } => 3,
        }
    }
}

// ============================================================
// COMMAND PALETTE STATE
// ============================================================

/// State for the command palette widget.
pub struct CommandPaletteState {
    /// Current search query
    pub query: String,
    /// Cursor position within query
    pub cursor_pos: usize,
    /// Currently selected item index
    pub selected_index: usize,
    /// Scroll offset for long lists
    pub scroll_offset: usize,
    /// All available items
    pub items: Vec<PaletteItem>,
    /// Filtered items with scores: (original_index, score)
    pub filtered_items: Vec<(usize, i32)>,
    /// Recently used items
    pub recent: Vec<PaletteItem>,
    /// Number of visible items in the current view
    pub visible_count: usize,
}

impl Default for CommandPaletteState {
    fn default() -> Self {
        Self::new()
    }
}

impl CommandPaletteState {
    /// Creates a new command palette state.
    pub fn new() -> Self {
        Self {
            query: String::new(),
            cursor_pos: 0,
            selected_index: 0,
            scroll_offset: 0,
            items: Vec::new(),
            filtered_items: Vec::new(),
            recent: Vec::new(),
            visible_count: 10,
        }
    }

    /// Updates filtered items based on the current query.
    pub fn filter(&mut self) {
        self.filtered_items.clear();

        if self.query.is_empty() {
            // Show all items with default score, sorted by category
            let mut items_with_indices: Vec<(usize, i32, u8)> = self
                .items
                .iter()
                .enumerate()
                .map(|(idx, item)| (idx, 0i32, item.sort_key()))
                .collect();

            items_with_indices.sort_by_key(|(_, _, sort_key)| *sort_key);

            self.filtered_items = items_with_indices
                .into_iter()
                .map(|(idx, score, _)| (idx, score))
                .collect();
        } else {
            // Fuzzy match against query
            let query_lower = self.query.to_lowercase();

            for (idx, item) in self.items.iter().enumerate() {
                let text = item.display_text().to_lowercase();
                if let Some(score) = fuzzy_score(&query_lower, &text) {
                    self.filtered_items.push((idx, score));
                }
            }

            // Sort by score descending
            self.filtered_items.sort_by(|a, b| b.1.cmp(&a.1));
        }

        // Reset selection to top
        self.selected_index = 0;
        self.scroll_offset = 0;
    }

    /// Inserts a character at the cursor position.
    pub fn insert_char(&mut self, c: char) {
        self.query.insert(self.cursor_pos, c);
        self.cursor_pos += c.len_utf8();
        self.filter();
    }

    /// Deletes the character before the cursor (backspace).
    pub fn backspace(&mut self) {
        if self.cursor_pos > 0 {
            // Find the previous character boundary
            let prev_pos = self.query[..self.cursor_pos]
                .char_indices()
                .last()
                .map(|(i, _)| i)
                .unwrap_or(0);

            self.query.remove(prev_pos);
            self.cursor_pos = prev_pos;
            self.filter();
        }
    }

    /// Deletes the character at the cursor (delete key).
    pub fn delete(&mut self) {
        if self.cursor_pos < self.query.len() {
            self.query.remove(self.cursor_pos);
            self.filter();
        }
    }

    /// Moves the cursor left.
    pub fn cursor_left(&mut self) {
        if self.cursor_pos > 0 {
            // Find the previous character boundary
            self.cursor_pos = self.query[..self.cursor_pos]
                .char_indices()
                .last()
                .map(|(i, _)| i)
                .unwrap_or(0);
        }
    }

    /// Moves the cursor right.
    pub fn cursor_right(&mut self) {
        if self.cursor_pos < self.query.len() {
            // Find the next character boundary
            self.cursor_pos = self.query[self.cursor_pos..]
                .char_indices()
                .nth(1)
                .map(|(i, _)| self.cursor_pos + i)
                .unwrap_or(self.query.len());
        }
    }

    /// Moves the cursor to the start.
    pub fn cursor_home(&mut self) {
        self.cursor_pos = 0;
    }

    /// Moves the cursor to the end.
    pub fn cursor_end(&mut self) {
        self.cursor_pos = self.query.len();
    }

    /// Moves selection up with wrap-around.
    pub fn select_prev(&mut self) {
        let total = self.total_display_count();
        if total == 0 {
            return;
        }
        if self.selected_index > 0 {
            self.selected_index -= 1;
            // Adjust scroll if needed
            if self.selected_index < self.scroll_offset {
                self.scroll_offset = self.selected_index;
            }
        } else {
            // Wrap to last item
            self.selected_index = total - 1;
            // Scroll to show last items
            if total > self.visible_count {
                self.scroll_offset = total - self.visible_count;
            }
        }
    }

    /// Moves selection down with wrap-around.
    pub fn select_next(&mut self) {
        let total = self.total_display_count();
        if total == 0 {
            return;
        }
        if self.selected_index < total.saturating_sub(1) {
            self.selected_index += 1;
            // Adjust scroll if needed
            if self.selected_index >= self.scroll_offset + self.visible_count {
                self.scroll_offset = self.selected_index.saturating_sub(self.visible_count - 1);
            }
        } else {
            // Wrap to first item
            self.selected_index = 0;
            self.scroll_offset = 0;
        }
    }

    /// Returns the total number of displayable items.
    fn total_display_count(&self) -> usize {
        if self.query.is_empty() {
            self.recent.len().min(3) + self.filtered_items.len()
        } else {
            self.filtered_items.len()
        }
    }

    /// Returns the currently selected item.
    pub fn selected(&self) -> Option<&PaletteItem> {
        if self.query.is_empty() {
            let recent_count = self.recent.len().min(3);
            if self.selected_index < recent_count {
                return self.recent.get(self.selected_index);
            }

            let filtered_idx = self.selected_index - recent_count;
            self.filtered_items
                .get(filtered_idx)
                .map(|(idx, _)| &self.items[*idx])
        } else {
            self.filtered_items
                .get(self.selected_index)
                .map(|(idx, _)| &self.items[*idx])
        }
    }

    /// Adds an item to the recent list.
    pub fn add_recent(&mut self, item: PaletteItem) {
        // Remove duplicates
        let display_text = item.display_text().to_string();
        self.recent.retain(|r| r.display_text() != display_text);

        // Add to front
        self.recent.insert(0, item);

        // Keep only last 10
        self.recent.truncate(10);
    }

    /// Loads commands from a registry.
    pub fn load_commands(&mut self, registry: &CommandRegistry) {
        // Clear existing command items
        self.items
            .retain(|item| !matches!(item, PaletteItem::Command { .. }));

        // Add all visible commands
        for cmd in registry.all() {
            let shortcut = get_command_shortcut(cmd.name);
            self.items.push(PaletteItem::Command {
                name: cmd.name.to_string(),
                description: cmd.description.to_string(),
                shortcut,
                category: cmd.category,
            });
        }

        // Re-filter
        self.filter();
    }

    /// Loads sessions into the palette.
    pub fn load_sessions(&mut self, sessions: &[SessionSummary]) {
        // Clear existing session items
        self.items
            .retain(|item| !matches!(item, PaletteItem::Session { .. }));

        // Add sessions
        for session in sessions {
            self.items.push(PaletteItem::Session {
                id: session.id.to_string(),
                title: session.title.clone(),
                relative_time: session.relative_time(),
            });
        }

        // Re-filter
        self.filter();
    }

    /// Adds a file to the palette.
    pub fn add_file(&mut self, path: String, line: Option<usize>) {
        self.items.push(PaletteItem::File { path, line });
        self.filter();
    }

    /// Clears the query and resets selection.
    pub fn clear(&mut self) {
        self.query.clear();
        self.cursor_pos = 0;
        self.selected_index = 0;
        self.scroll_offset = 0;
        self.filter();
    }

    /// Resets the entire state.
    pub fn reset(&mut self) {
        self.clear();
        self.items.clear();
        self.filtered_items.clear();
    }
}

/// Returns the keyboard shortcut for a command, if known.
fn get_command_shortcut(name: &str) -> Option<String> {
    match name {
        "help" => Some("[?]".to_string()),
        "settings" => Some("[Ctrl+,]".to_string()),
        "model" => Some("[Ctrl+M]".to_string()),
        "palette" => Some("[Ctrl+P]".to_string()),
        "quit" => Some("[Ctrl+Q]".to_string()),
        "new" => Some("[Ctrl+N]".to_string()),
        "clear" => Some("[Ctrl+L]".to_string()),
        _ => None,
    }
}

// ============================================================
// FUZZY SCORING
// ============================================================

/// Computes a fuzzy match score for pattern against text.
///
/// Returns `Some(score)` if the pattern matches, `None` otherwise.
/// Higher scores indicate better matches.
fn fuzzy_score(pattern: &str, text: &str) -> Option<i32> {
    if pattern.is_empty() {
        return Some(0);
    }

    // Exact match - highest score
    if text == pattern {
        return Some(1000);
    }

    // Prefix match - high score
    if text.starts_with(pattern) {
        return Some(500 + (100 - text.len().min(100) as i32));
    }

    // Contains - medium score
    if text.contains(pattern) {
        let pos = text.find(pattern).unwrap_or(0);
        return Some(200 - pos.min(100) as i32);
    }

    // Subsequence match - lower score
    let mut pattern_chars = pattern.chars().peekable();
    let mut score = 0;
    let mut consecutive = 0;
    let mut last_match_pos: Option<usize> = None;

    for (i, c) in text.chars().enumerate() {
        if pattern_chars.peek() == Some(&c) {
            pattern_chars.next();

            // Bonus for consecutive matches
            if let Some(last) = last_match_pos {
                if last + 1 == i {
                    consecutive += 1;
                    score += 10 + consecutive * 5;
                } else {
                    consecutive = 0;
                    score += 10;
                }
            } else {
                consecutive = 0;
                score += 10;
            }

            // Bonus for matching at word boundary
            if i == 0 {
                score += 20;
            } else if let Some(prev_char) = text.chars().nth(i - 1) {
                if prev_char == '_' || prev_char == '-' || prev_char == ' ' {
                    score += 20;
                }
            }

            last_match_pos = Some(i);
        }
    }

    if pattern_chars.peek().is_none() {
        Some(score)
    } else {
        None
    }
}

// ============================================================
// COMMAND PALETTE WIDGET
// ============================================================

/// Widget for rendering the command palette.
pub struct CommandPalette<'a> {
    /// Reference to the palette state
    state: &'a CommandPaletteState,
    /// Widget width (0 = auto)
    width: u16,
    /// Widget height (0 = auto)
    height: u16,
}

impl<'a> CommandPalette<'a> {
    /// Creates a new command palette widget.
    pub fn new(state: &'a CommandPaletteState) -> Self {
        Self {
            state,
            width: 0,
            height: 0,
        }
    }

    /// Sets the size of the palette.
    pub fn size(mut self, width: u16, height: u16) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    /// Renders the background.
    fn render_background(&self, area: Rect, buf: &mut Buffer) {
        for y in area.y..area.y + area.height {
            for x in area.x..area.x + area.width {
                if let Some(cell) = buf.cell_mut((x, y)) {
                    cell.set_char(' ').set_style(Style::default().bg(SURFACE_0));
                }
            }
        }
    }

    /// Renders the border.
    fn render_border(&self, area: Rect, buf: &mut Buffer) {
        let border_style = Style::default().fg(BORDER_FOCUS);

        // Top border
        if area.width >= 2 {
            buf.set_string(area.x, area.y, "+", border_style);
            for x in (area.x + 1)..(area.x + area.width - 1) {
                buf.set_string(x, area.y, "-", border_style);
            }
            buf.set_string(area.x + area.width - 1, area.y, "+", border_style);
        }

        // Sides
        for y in (area.y + 1)..(area.y + area.height - 1) {
            buf.set_string(area.x, y, "|", border_style);
            if area.width > 1 {
                buf.set_string(area.x + area.width - 1, y, "|", border_style);
            }
        }

        // Bottom border
        if area.height >= 2 {
            buf.set_string(area.x, area.y + area.height - 1, "+", border_style);
            for x in (area.x + 1)..(area.x + area.width - 1) {
                buf.set_string(x, area.y + area.height - 1, "-", border_style);
            }
            buf.set_string(
                area.x + area.width - 1,
                area.y + area.height - 1,
                "+",
                border_style,
            );
        }
    }

    /// Renders the search input area.
    fn render_input(&self, area: Rect, buf: &mut Buffer) {
        if area.height < 3 {
            return;
        }

        let y = area.y + 1;
        let input_width = area.width.saturating_sub(4) as usize;

        // Prompt
        buf.set_string(
            area.x + 2,
            y,
            "> ",
            Style::default().fg(CYAN_PRIMARY).bg(SURFACE_0),
        );

        // Query text (truncated if needed)
        let query_display: String = self
            .state
            .query
            .chars()
            .take(input_width.saturating_sub(12))
            .collect();
        buf.set_string(
            area.x + 4,
            y,
            &query_display,
            Style::default().fg(TEXT).bg(SURFACE_0),
        );

        // Cursor
        let display_cursor_pos = self
            .state
            .query
            .chars()
            .take(self.state.cursor_pos)
            .count()
            .min(input_width.saturating_sub(12));
        let cursor_x = area.x + 4 + display_cursor_pos as u16;
        if cursor_x < area.x + area.width - 2 {
            if let Some(cell) = buf.cell_mut((cursor_x, y)) {
                cell.set_style(Style::default().fg(VOID).bg(CYAN_PRIMARY));
            }
        }

        // Hint on right
        let hint = "[Ctrl+P]";
        let hint_x = area.x + area.width.saturating_sub(hint.len() as u16 + 2);
        if hint_x > area.x + 10 {
            buf.set_string(
                hint_x,
                y,
                hint,
                Style::default().fg(TEXT_MUTED).bg(SURFACE_0),
            );
        }

        // Separator line
        let sep_y = area.y + 2;
        if sep_y < area.y + area.height - 1 {
            for x in (area.x + 1)..(area.x + area.width - 1) {
                buf.set_string(x, sep_y, "-", Style::default().fg(BORDER).bg(SURFACE_0));
            }
        }
    }

    /// Renders the list of items.
    fn render_items(&self, area: Rect, buf: &mut Buffer) {
        if area.height < 5 {
            return;
        }

        let start_y = area.y + 3;
        let end_y = area.y + area.height.saturating_sub(2);
        let item_width = area.width.saturating_sub(4);

        if start_y >= end_y {
            return;
        }

        let mut current_y = start_y;
        let mut display_index = 0;
        let mut current_category: Option<&str> = None;

        // First show recent items if query is empty
        if self.state.query.is_empty() && !self.state.recent.is_empty() {
            // Category header
            if current_y < end_y {
                buf.set_string(
                    area.x + 2,
                    current_y,
                    "Recent",
                    Style::default().fg(TEXT_MUTED).bg(SURFACE_0),
                );
                current_y += 1;
            }

            for (i, item) in self.state.recent.iter().take(3).enumerate() {
                if current_y >= end_y {
                    break;
                }

                let is_selected = self.state.selected_index == display_index;
                self.render_item(area.x + 2, current_y, item_width, item, is_selected, buf);
                current_y += 1;
                display_index += 1;
            }

            // Add spacing after recent section
            if current_y < end_y && !self.state.filtered_items.is_empty() {
                current_y += 1;
            }
        }

        // Show filtered items grouped by category
        for (item_idx, _score) in &self.state.filtered_items {
            if current_y >= end_y {
                break;
            }

            let item = &self.state.items[*item_idx];
            let cat = item.category_name();

            // Category header
            if current_category != Some(cat) {
                if current_y + 1 >= end_y {
                    break;
                }

                current_category = Some(cat);
                buf.set_string(
                    area.x + 2,
                    current_y,
                    cat,
                    Style::default().fg(TEXT_MUTED).bg(SURFACE_0),
                );
                current_y += 1;
            }

            if current_y >= end_y {
                break;
            }

            let is_selected = self.state.selected_index == display_index;
            self.render_item(area.x + 2, current_y, item_width, item, is_selected, buf);
            current_y += 1;
            display_index += 1;
        }
    }

    /// Renders a single item.
    fn render_item(
        &self,
        x: u16,
        y: u16,
        width: u16,
        item: &PaletteItem,
        selected: bool,
        buf: &mut Buffer,
    ) {
        let style = if selected {
            Style::default().fg(VOID).bg(CYAN_PRIMARY)
        } else {
            Style::default().fg(TEXT).bg(SURFACE_0)
        };

        // Clear line with background
        for dx in 0..width {
            if let Some(cell) = buf.cell_mut((x + dx, y)) {
                cell.set_char(' ').set_style(style);
            }
        }

        let mut current_x = x + 1;

        // Prefix
        let prefix = item.prefix();
        if !prefix.is_empty() {
            buf.set_string(current_x, y, prefix, style);
            current_x += prefix.len() as u16 + 1;
        }

        // Main text
        let text = item.display_text();
        let max_text_len = (width as usize).saturating_sub((current_x - x) as usize + 15);
        let display_text: String = text.chars().take(max_text_len).collect();
        buf.set_string(current_x, y, &display_text, style);
        current_x += display_text.len() as u16;

        // Detail/description
        if let Some(detail) = item.detail_text() {
            let detail_style = if selected {
                Style::default().fg(SURFACE_2).bg(CYAN_PRIMARY)
            } else {
                Style::default().fg(TEXT_DIM).bg(SURFACE_0)
            };

            let detail_x = current_x + 2;
            let max_detail = (width as usize).saturating_sub((detail_x - x) as usize + 12);
            if max_detail > 3 {
                let truncated: String = detail.chars().take(max_detail).collect();
                buf.set_string(detail_x, y, &truncated, detail_style);
            }
        }

        // Shortcut
        if let Some(shortcut) = item.shortcut() {
            let shortcut_style = if selected {
                Style::default().fg(SKY_BLUE).bg(CYAN_PRIMARY)
            } else {
                Style::default().fg(SKY_BLUE).bg(SURFACE_0)
            };

            let shortcut_x = x + width.saturating_sub(shortcut.len() as u16 + 1);
            if shortcut_x > current_x + 2 {
                buf.set_string(shortcut_x, y, shortcut, shortcut_style);
            }
        }
    }

    /// Renders the footer with keyboard hints.
    fn render_footer(&self, area: Rect, buf: &mut Buffer) {
        if area.height < 2 {
            return;
        }

        let hint_y = area.y + area.height.saturating_sub(2);
        if hint_y <= area.y + 3 {
            return;
        }

        // Clear line
        for dx in 1..(area.width.saturating_sub(1)) {
            if let Some(cell) = buf.cell_mut((area.x + dx, hint_y)) {
                cell.set_char(' ').set_style(Style::default().bg(SURFACE_0));
            }
        }

        let hints = "[Up/Down] Navigate  [Enter] Select  [Esc] Close";
        let hints_len = hints.len() as u16;
        let x = area.x + (area.width.saturating_sub(hints_len)) / 2;

        buf.set_string(
            x,
            hint_y,
            hints,
            Style::default().fg(TEXT_MUTED).bg(SURFACE_0),
        );
    }
}

impl Widget for CommandPalette<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        // Calculate dimensions
        let max_width = if self.width > 0 {
            self.width
        } else {
            70.min(area.width.saturating_sub(4))
        };

        let max_height = if self.height > 0 {
            self.height
        } else {
            20.min(area.height.saturating_sub(4))
        };

        if max_width < 20 || max_height < 8 {
            return; // Too small to render
        }

        // Center the palette
        let x = area.x + (area.width.saturating_sub(max_width)) / 2;
        let y = area.y + (area.height.saturating_sub(max_height)) / 2;
        let palette_area = Rect::new(x, y, max_width, max_height);

        // Render components
        self.render_background(palette_area, buf);
        self.render_border(palette_area, buf);
        self.render_input(palette_area, buf);
        self.render_items(palette_area, buf);
        self.render_footer(palette_area, buf);
    }
}

// ============================================================
// TESTS
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_palette_item_display_text() {
        let cmd = PaletteItem::Command {
            name: "help".to_string(),
            description: "Show help".to_string(),
            shortcut: Some("[?]".to_string()),
            category: CommandCategory::General,
        };
        assert_eq!(cmd.display_text(), "help");

        let file = PaletteItem::File {
            path: "src/main.rs".to_string(),
            line: Some(42),
        };
        assert_eq!(file.display_text(), "src/main.rs");

        let session = PaletteItem::Session {
            id: "abc123".to_string(),
            title: "Bug fix".to_string(),
            relative_time: "2h ago".to_string(),
        };
        assert_eq!(session.display_text(), "Bug fix");
    }

    #[test]
    fn test_palette_item_prefix() {
        let cmd = PaletteItem::Command {
            name: "help".to_string(),
            description: "Show help".to_string(),
            shortcut: None,
            category: CommandCategory::General,
        };
        assert_eq!(cmd.prefix(), "/");

        let file = PaletteItem::File {
            path: "test.rs".to_string(),
            line: None,
        };
        assert_eq!(file.prefix(), "");

        let session = PaletteItem::Session {
            id: "123".to_string(),
            title: "Test".to_string(),
            relative_time: "1h ago".to_string(),
        };
        assert_eq!(session.prefix(), "[s]");

        let recent_cmd = PaletteItem::Recent {
            text: "model".to_string(),
            item_type: RecentType::Command,
        };
        assert_eq!(recent_cmd.prefix(), "/");

        let recent_file = PaletteItem::Recent {
            text: "main.rs".to_string(),
            item_type: RecentType::File,
        };
        assert_eq!(recent_file.prefix(), "");

        let recent_session = PaletteItem::Recent {
            text: "Session".to_string(),
            item_type: RecentType::Session,
        };
        assert_eq!(recent_session.prefix(), "[s]");
    }

    #[test]
    fn test_palette_item_category_name() {
        let cmd = PaletteItem::Command {
            name: "help".to_string(),
            description: "Show help".to_string(),
            shortcut: None,
            category: CommandCategory::General,
        };
        assert_eq!(cmd.category_name(), "General");

        let file = PaletteItem::File {
            path: "test.rs".to_string(),
            line: None,
        };
        assert_eq!(file.category_name(), "Files");

        let session = PaletteItem::Session {
            id: "123".to_string(),
            title: "Test".to_string(),
            relative_time: "1h ago".to_string(),
        };
        assert_eq!(session.category_name(), "Sessions");
    }

    #[test]
    fn test_fuzzy_score_exact_match() {
        assert_eq!(fuzzy_score("help", "help"), Some(1000));
    }

    #[test]
    fn test_fuzzy_score_prefix_match() {
        let score = fuzzy_score("hel", "help").unwrap();
        assert!(score >= 500 && score < 1000);
    }

    #[test]
    fn test_fuzzy_score_contains() {
        let score = fuzzy_score("mod", "model").unwrap();
        // "mod" at start of "model" gets prefix bonus (500+)
        assert!(score >= 500);
    }

    #[test]
    fn test_fuzzy_score_subsequence() {
        // "hl" in "help" - h at pos 0, l at pos 3 (not consecutive)
        let score = fuzzy_score("hl", "help").unwrap();
        // h gets 10 + 20 (word boundary), l gets 10 = 40
        assert!(score > 0);
    }

    #[test]
    fn test_fuzzy_score_no_match() {
        assert!(fuzzy_score("xyz", "help").is_none());
    }

    #[test]
    fn test_fuzzy_score_empty_pattern() {
        assert_eq!(fuzzy_score("", "anything"), Some(0));
    }

    #[test]
    fn test_state_new() {
        let state = CommandPaletteState::new();
        assert!(state.query.is_empty());
        assert_eq!(state.cursor_pos, 0);
        assert_eq!(state.selected_index, 0);
        assert!(state.items.is_empty());
        assert!(state.filtered_items.is_empty());
        assert!(state.recent.is_empty());
    }

    #[test]
    fn test_state_insert_char() {
        let mut state = CommandPaletteState::new();
        state.insert_char('h');
        state.insert_char('e');
        state.insert_char('l');
        state.insert_char('p');

        assert_eq!(state.query, "help");
        assert_eq!(state.cursor_pos, 4);
    }

    #[test]
    fn test_state_backspace() {
        let mut state = CommandPaletteState::new();
        state.query = "help".to_string();
        state.cursor_pos = 4;

        state.backspace();
        assert_eq!(state.query, "hel");
        assert_eq!(state.cursor_pos, 3);

        state.backspace();
        assert_eq!(state.query, "he");
        assert_eq!(state.cursor_pos, 2);
    }

    #[test]
    fn test_state_backspace_at_start() {
        let mut state = CommandPaletteState::new();
        state.query = "help".to_string();
        state.cursor_pos = 0;

        state.backspace();
        assert_eq!(state.query, "help");
        assert_eq!(state.cursor_pos, 0);
    }

    #[test]
    fn test_state_delete() {
        let mut state = CommandPaletteState::new();
        state.query = "help".to_string();
        state.cursor_pos = 0;

        state.delete();
        assert_eq!(state.query, "elp");
        assert_eq!(state.cursor_pos, 0);
    }

    #[test]
    fn test_state_cursor_movement() {
        let mut state = CommandPaletteState::new();
        state.query = "help".to_string();
        state.cursor_pos = 2;

        state.cursor_left();
        assert_eq!(state.cursor_pos, 1);

        state.cursor_left();
        assert_eq!(state.cursor_pos, 0);

        state.cursor_left();
        assert_eq!(state.cursor_pos, 0); // Can't go below 0

        state.cursor_right();
        assert_eq!(state.cursor_pos, 1);

        state.cursor_end();
        assert_eq!(state.cursor_pos, 4);

        state.cursor_home();
        assert_eq!(state.cursor_pos, 0);
    }

    #[test]
    fn test_state_select_navigation() {
        let mut state = CommandPaletteState::new();
        state.items = vec![
            PaletteItem::Command {
                name: "help".to_string(),
                description: "Help".to_string(),
                shortcut: None,
                category: CommandCategory::General,
            },
            PaletteItem::Command {
                name: "quit".to_string(),
                description: "Quit".to_string(),
                shortcut: None,
                category: CommandCategory::General,
            },
            PaletteItem::Command {
                name: "model".to_string(),
                description: "Model".to_string(),
                shortcut: None,
                category: CommandCategory::Model,
            },
        ];
        state.filter();
        let total = state.filtered_items.len();

        assert_eq!(state.selected_index, 0);

        state.select_next();
        assert_eq!(state.selected_index, 1);

        state.select_next();
        assert_eq!(state.selected_index, 2);

        // Wrap around to first when going beyond last
        state.select_next();
        assert_eq!(state.selected_index, 0);

        state.select_prev();
        assert_eq!(state.selected_index, total - 1); // Wrap to last

        state.select_prev();
        assert_eq!(state.selected_index, total - 2);
    }

    #[test]
    fn test_state_filter() {
        let mut state = CommandPaletteState::new();
        state.items = vec![
            PaletteItem::Command {
                name: "help".to_string(),
                description: "Show help".to_string(),
                shortcut: None,
                category: CommandCategory::General,
            },
            PaletteItem::Command {
                name: "history".to_string(),
                description: "Show history".to_string(),
                shortcut: None,
                category: CommandCategory::Navigation,
            },
            PaletteItem::Command {
                name: "model".to_string(),
                description: "Switch model".to_string(),
                shortcut: None,
                category: CommandCategory::Model,
            },
        ];

        // Empty query shows all
        state.filter();
        assert_eq!(state.filtered_items.len(), 3);

        // Filter by "h" matches "help" and "history"
        state.query = "h".to_string();
        state.filter();
        assert_eq!(state.filtered_items.len(), 2);

        // Filter by "mod" matches only "model"
        state.query = "mod".to_string();
        state.filter();
        assert_eq!(state.filtered_items.len(), 1);

        // Filter by "xyz" matches nothing
        state.query = "xyz".to_string();
        state.filter();
        assert_eq!(state.filtered_items.len(), 0);
    }

    #[test]
    fn test_state_add_recent() {
        let mut state = CommandPaletteState::new();

        let item1 = PaletteItem::Recent {
            text: "help".to_string(),
            item_type: RecentType::Command,
        };
        state.add_recent(item1);
        assert_eq!(state.recent.len(), 1);

        let item2 = PaletteItem::Recent {
            text: "model".to_string(),
            item_type: RecentType::Command,
        };
        state.add_recent(item2);
        assert_eq!(state.recent.len(), 2);

        // Most recent should be first
        assert_eq!(state.recent[0].display_text(), "model");
        assert_eq!(state.recent[1].display_text(), "help");

        // Adding duplicate should move to front
        let item3 = PaletteItem::Recent {
            text: "help".to_string(),
            item_type: RecentType::Command,
        };
        state.add_recent(item3);
        assert_eq!(state.recent.len(), 2);
        assert_eq!(state.recent[0].display_text(), "help");
    }

    #[test]
    fn test_state_clear() {
        let mut state = CommandPaletteState::new();
        state.query = "test".to_string();
        state.cursor_pos = 4;
        state.selected_index = 5;
        state.scroll_offset = 2;

        state.clear();

        assert!(state.query.is_empty());
        assert_eq!(state.cursor_pos, 0);
        assert_eq!(state.selected_index, 0);
        assert_eq!(state.scroll_offset, 0);
    }

    #[test]
    fn test_state_selected() {
        let mut state = CommandPaletteState::new();
        state.items = vec![
            PaletteItem::Command {
                name: "help".to_string(),
                description: "Help".to_string(),
                shortcut: None,
                category: CommandCategory::General,
            },
            PaletteItem::Command {
                name: "quit".to_string(),
                description: "Quit".to_string(),
                shortcut: None,
                category: CommandCategory::General,
            },
        ];
        state.filter();

        assert_eq!(state.selected().unwrap().display_text(), "help");

        state.selected_index = 1;
        assert_eq!(state.selected().unwrap().display_text(), "quit");
    }

    #[test]
    fn test_command_shortcuts() {
        assert_eq!(get_command_shortcut("help"), Some("[?]".to_string()));
        assert_eq!(
            get_command_shortcut("settings"),
            Some("[Ctrl+,]".to_string())
        );
        assert_eq!(get_command_shortcut("model"), Some("[Ctrl+M]".to_string()));
        assert_eq!(get_command_shortcut("unknown"), None);
    }

    #[test]
    fn test_widget_creation() {
        let state = CommandPaletteState::new();
        let widget = CommandPalette::new(&state);
        assert_eq!(widget.width, 0);
        assert_eq!(widget.height, 0);

        let widget = CommandPalette::new(&state).size(80, 24);
        assert_eq!(widget.width, 80);
        assert_eq!(widget.height, 24);
    }
}
