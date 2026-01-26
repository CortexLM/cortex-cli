//! Transcript Overlay Widget for Backtrack History Navigation.
//!
//! This widget displays the conversation history in an overlay, allowing
//! the user to navigate and select a point to roll back to.
//!
//! ## Features
//!
//! - Full-screen overlay with semi-transparent background
//! - Scrollable list of user messages (turn entries)
//! - Keyboard navigation (Esc/↑ to go back, →/↓ to go forward)
//! - Visual highlight of selected entry
//! - Preview of message content
//! - Confirmation hint at bottom

use ratatui::{
    buffer::Buffer,
    layout::{Alignment, Constraint, Layout, Margin, Rect},
    style::{Color, Modifier, Style, Stylize},
    text::{Line, Span, Text},
    widgets::{
        Block, BorderType, Borders, Clear, List, ListItem, ListState, Padding, Paragraph,
        Scrollbar, ScrollbarOrientation, ScrollbarState, StatefulWidget, Widget, Wrap,
    },
};

use crate::backtrack::{BacktrackState, HistoryEntry};

/// Colors for the transcript overlay (Ocean/Cyan theme).
#[derive(Debug, Clone)]
pub struct TranscriptOverlayColors {
    /// Background color of the overlay.
    pub background: Color,
    /// Border color.
    pub border: Color,
    /// Title color.
    pub title: Color,
    /// Normal text color.
    pub text: Color,
    /// Highlighted/selected item background.
    pub highlight_bg: Color,
    /// Highlighted/selected item text.
    pub highlight_fg: Color,
    /// Dimmed text (hints, timestamps).
    pub dimmed: Color,
    /// Accent color for indicators.
    pub accent: Color,
}

impl Default for TranscriptOverlayColors {
    fn default() -> Self {
        Self {
            background: Color::Rgb(20, 25, 35),
            border: Color::Rgb(0, 150, 180),
            title: Color::Rgb(0, 200, 220),
            text: Color::Rgb(200, 210, 220),
            highlight_bg: Color::Rgb(0, 100, 130),
            highlight_fg: Color::Rgb(255, 255, 255),
            dimmed: Color::Rgb(100, 110, 120),
            accent: Color::Rgb(0, 220, 180),
        }
    }
}

/// Widget state for the transcript overlay.
#[derive(Debug, Default)]
pub struct TranscriptOverlayState {
    /// List widget state for selection.
    list_state: ListState,
    /// Scrollbar state.
    scrollbar_state: ScrollbarState,
    /// Whether the overlay is visible.
    visible: bool,
}

impl TranscriptOverlayState {
    /// Create a new overlay state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Show the overlay and select the first item.
    pub fn show(&mut self, item_count: usize) {
        self.visible = true;
        self.list_state.select(Some(0));
        self.scrollbar_state = ScrollbarState::new(item_count);
    }

    /// Hide the overlay.
    pub fn hide(&mut self) {
        self.visible = false;
        self.list_state.select(None);
    }

    /// Check if the overlay is visible.
    pub fn is_visible(&self) -> bool {
        self.visible
    }

    /// Update the selected position.
    pub fn set_position(&mut self, position: usize) {
        self.list_state.select(Some(position));
        self.scrollbar_state = self.scrollbar_state.position(position);
    }

    /// Get the current selected position.
    pub fn position(&self) -> Option<usize> {
        self.list_state.selected()
    }
}

/// The transcript overlay widget for displaying backtrack history.
pub struct TranscriptOverlay<'a> {
    /// History entries to display.
    entries: &'a [HistoryEntry],
    /// Color scheme.
    colors: TranscriptOverlayColors,
    /// Title text.
    title: &'a str,
    /// Footer hint text.
    footer_hint: &'a str,
}

impl<'a> TranscriptOverlay<'a> {
    /// Create a new transcript overlay.
    pub fn new(entries: &'a [HistoryEntry]) -> Self {
        Self {
            entries,
            colors: TranscriptOverlayColors::default(),
            title: " ⏪ Backtrack History ",
            footer_hint: " Esc/↑: Back • →/↓: Forward • Enter: Confirm • q: Cancel ",
        }
    }

    /// Set custom colors.
    pub fn colors(mut self, colors: TranscriptOverlayColors) -> Self {
        self.colors = colors;
        self
    }

    /// Set custom title.
    pub fn title(mut self, title: &'a str) -> Self {
        self.title = title;
        self
    }

    /// Set custom footer hint.
    pub fn footer_hint(mut self, hint: &'a str) -> Self {
        self.footer_hint = hint;
        self
    }

    /// Calculate the centered overlay area within the terminal.
    fn calculate_overlay_area(&self, area: Rect) -> Rect {
        // Overlay takes 80% width, 70% height, centered
        let width = (area.width as f32 * 0.8).min(100.0) as u16;
        let height = (area.height as f32 * 0.7).min(30.0) as u16;

        let x = (area.width.saturating_sub(width)) / 2;
        let y = (area.height.saturating_sub(height)) / 2;

        Rect::new(x, y, width, height)
    }

    /// Build list items from history entries.
    fn build_list_items(&self, selected: Option<usize>, width: u16) -> Vec<ListItem<'a>> {
        self.entries
            .iter()
            .enumerate()
            .map(|(idx, entry)| {
                let is_selected = selected == Some(idx);
                let indicator = if is_selected { "▶ " } else { "  " };

                // Truncate message for display
                let max_msg_len = (width as usize).saturating_sub(15);
                let msg_display = if entry.user_message.len() > max_msg_len {
                    format!("{}...", &entry.user_message[..max_msg_len.saturating_sub(3)])
                } else {
                    entry.user_message.clone()
                };

                // Format: "▶ [turn_id] message..."
                let line = Line::from(vec![
                    Span::styled(
                        indicator,
                        Style::default().fg(self.colors.accent),
                    ),
                    Span::styled(
                        format!("[{}] ", idx + 1),
                        Style::default()
                            .fg(self.colors.dimmed)
                            .add_modifier(Modifier::DIM),
                    ),
                    Span::styled(
                        msg_display,
                        if is_selected {
                            Style::default()
                                .fg(self.colors.highlight_fg)
                                .add_modifier(Modifier::BOLD)
                        } else {
                            Style::default().fg(self.colors.text)
                        },
                    ),
                ]);

                ListItem::new(line)
            })
            .collect()
    }
}

impl<'a> StatefulWidget for TranscriptOverlay<'a> {
    type State = TranscriptOverlayState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut Self::State) {
        if !state.visible || self.entries.is_empty() {
            return;
        }

        // Calculate overlay position
        let overlay_area = self.calculate_overlay_area(area);

        // Clear the overlay area
        Clear.render(overlay_area, buf);

        // Fill background
        for y in overlay_area.y..overlay_area.y + overlay_area.height {
            for x in overlay_area.x..overlay_area.x + overlay_area.width {
                if let Some(cell) = buf.cell_mut((x, y)) {
                    cell.set_bg(self.colors.background);
                }
            }
        }

        // Create the main block with border
        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(self.colors.border))
            .title(Span::styled(
                self.title,
                Style::default()
                    .fg(self.colors.title)
                    .add_modifier(Modifier::BOLD),
            ))
            .title_alignment(Alignment::Center)
            .padding(Padding::horizontal(1));

        // Layout: header info, list, footer hint
        let inner = block.inner(overlay_area);
        block.render(overlay_area, buf);

        let chunks = Layout::vertical([
            Constraint::Length(2), // Header info
            Constraint::Min(3),    // List
            Constraint::Length(2), // Footer
        ])
        .split(inner);

        // Header: shows context
        let header_text = format!(
            "Select a turn to roll back to ({} entries)",
            self.entries.len()
        );
        let header = Paragraph::new(header_text)
            .style(Style::default().fg(self.colors.dimmed))
            .alignment(Alignment::Center);
        header.render(chunks[0], buf);

        // Build list items
        let items = self.build_list_items(state.list_state.selected(), chunks[1].width);

        // Create list with highlight
        let list = List::new(items)
            .highlight_style(
                Style::default()
                    .bg(self.colors.highlight_bg)
                    .fg(self.colors.highlight_fg)
                    .add_modifier(Modifier::BOLD),
            )
            .highlight_symbol("▶ ");

        // Render list with state
        StatefulWidget::render(list, chunks[1], buf, &mut state.list_state);

        // Render scrollbar if needed
        if self.entries.len() > chunks[1].height as usize {
            let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
                .begin_symbol(Some("↑"))
                .end_symbol(Some("↓"))
                .track_symbol(Some("│"))
                .thumb_symbol("█");

            let scrollbar_area = chunks[1].inner(Margin {
                vertical: 0,
                horizontal: 0,
            });

            state.scrollbar_state = state
                .scrollbar_state
                .content_length(self.entries.len())
                .viewport_content_length(chunks[1].height as usize);

            scrollbar.render(scrollbar_area, buf, &mut state.scrollbar_state);
        }

        // Footer hint
        let footer = Paragraph::new(self.footer_hint)
            .style(
                Style::default()
                    .fg(self.colors.accent)
                    .add_modifier(Modifier::DIM),
            )
            .alignment(Alignment::Center);
        footer.render(chunks[2], buf);
    }
}

/// Simple rendering function for use without state.
pub fn render_transcript_overlay(
    backtrack: &BacktrackState,
    area: Rect,
    buf: &mut Buffer,
    state: &mut TranscriptOverlayState,
) {
    if backtrack.is_overlay_open() {
        // Sync state position with backtrack state
        if let Some(pos) = backtrack.overlay_position() {
            state.set_position(pos);
        }
        if !state.is_visible() {
            state.show(backtrack.history().len());
        }

        let overlay = TranscriptOverlay::new(backtrack.history());
        overlay.render(area, buf, state);
    } else if state.is_visible() {
        state.hide();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_overlay_state_show_hide() {
        let mut state = TranscriptOverlayState::new();
        assert!(!state.is_visible());

        state.show(5);
        assert!(state.is_visible());
        assert_eq!(state.position(), Some(0));

        state.hide();
        assert!(!state.is_visible());
    }

    #[test]
    fn test_overlay_state_position() {
        let mut state = TranscriptOverlayState::new();
        state.show(10);

        state.set_position(5);
        assert_eq!(state.position(), Some(5));

        state.set_position(9);
        assert_eq!(state.position(), Some(9));
    }

    #[test]
    fn test_overlay_colors_default() {
        let colors = TranscriptOverlayColors::default();
        assert_eq!(colors.background, Color::Rgb(20, 25, 35));
        assert_eq!(colors.accent, Color::Rgb(0, 220, 180));
    }
}
