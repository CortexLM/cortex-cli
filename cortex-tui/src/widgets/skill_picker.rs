//! Skill picker widget for TUI.
//!
//! Provides a fuzzy-search popup for selecting skills to insert into the input.

use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph},
    Frame,
};

/// A skill entry in the picker.
#[derive(Debug, Clone)]
pub struct SkillEntry {
    /// Skill name (without $ prefix).
    pub name: String,
    /// Short description.
    pub description: String,
    /// Scope (repo, user, system, admin).
    pub scope: String,
}

/// Skill picker state.
pub struct SkillPicker {
    /// All available skills.
    skills: Vec<SkillEntry>,
    /// Filtered skills based on search.
    filtered: Vec<usize>,
    /// Current search query.
    query: String,
    /// List selection state.
    list_state: ListState,
    /// Whether the picker is visible.
    visible: bool,
}

impl Default for SkillPicker {
    fn default() -> Self {
        Self::new()
    }
}

impl SkillPicker {
    /// Create a new skill picker.
    pub fn new() -> Self {
        Self {
            skills: Vec::new(),
            filtered: Vec::new(),
            query: String::new(),
            list_state: ListState::default(),
            visible: false,
        }
    }

    /// Set the available skills.
    pub fn set_skills(&mut self, skills: Vec<SkillEntry>) {
        self.skills = skills;
        self.refresh_filter();
    }

    /// Show the picker.
    pub fn show(&mut self) {
        self.visible = true;
        self.query.clear();
        self.refresh_filter();
        if !self.filtered.is_empty() {
            self.list_state.select(Some(0));
        }
    }

    /// Hide the picker.
    pub fn hide(&mut self) {
        self.visible = false;
        self.query.clear();
    }

    /// Check if the picker is visible.
    pub fn is_visible(&self) -> bool {
        self.visible
    }

    /// Handle character input.
    pub fn on_char(&mut self, c: char) {
        self.query.push(c);
        self.refresh_filter();
    }

    /// Handle backspace.
    pub fn on_backspace(&mut self) {
        self.query.pop();
        self.refresh_filter();
    }

    /// Move selection up.
    pub fn select_previous(&mut self) {
        if self.filtered.is_empty() {
            return;
        }
        let i = match self.list_state.selected() {
            Some(i) if i > 0 => i - 1,
            Some(_) => self.filtered.len() - 1,
            None => 0,
        };
        self.list_state.select(Some(i));
    }

    /// Move selection down.
    pub fn select_next(&mut self) {
        if self.filtered.is_empty() {
            return;
        }
        let i = match self.list_state.selected() {
            Some(i) if i < self.filtered.len() - 1 => i + 1,
            Some(_) => 0,
            None => 0,
        };
        self.list_state.select(Some(i));
    }

    /// Get the currently selected skill name (with $ prefix).
    pub fn get_selected(&self) -> Option<String> {
        let idx = self.list_state.selected()?;
        let skill_idx = *self.filtered.get(idx)?;
        let skill = self.skills.get(skill_idx)?;
        Some(format!("${}", skill.name))
    }

    /// Refresh the filtered list based on current query.
    fn refresh_filter(&mut self) {
        self.filtered = self
            .skills
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                if self.query.is_empty() {
                    true
                } else {
                    fuzzy_match(&s.name, &self.query) || fuzzy_match(&s.description, &self.query)
                }
            })
            .map(|(i, _)| i)
            .collect();

        // Reset selection if out of bounds
        if let Some(selected) = self.list_state.selected() {
            if selected >= self.filtered.len() {
                self.list_state.select(if self.filtered.is_empty() {
                    None
                } else {
                    Some(0)
                });
            }
        } else if !self.filtered.is_empty() {
            self.list_state.select(Some(0));
        }
    }

    /// Render the skill picker.
    pub fn render(&mut self, frame: &mut Frame, area: Rect) {
        if !self.visible {
            return;
        }

        // Calculate popup area (centered, 60% width, 50% height)
        let popup_width = (area.width as f32 * 0.6) as u16;
        let popup_height = (area.height as f32 * 0.5) as u16;
        let popup_x = (area.width - popup_width) / 2;
        let popup_y = (area.height - popup_height) / 2;

        let popup_area = Rect::new(popup_x, popup_y, popup_width, popup_height);

        // Clear the background
        frame.render_widget(Clear, popup_area);

        // Split into search box and list
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .margin(1)
            .constraints([Constraint::Length(3), Constraint::Min(1)])
            .split(popup_area);

        // Render border
        let block = Block::default()
            .borders(Borders::ALL)
            .title(" Select Skill ($) ")
            .style(Style::default().fg(Color::Cyan));
        frame.render_widget(block, popup_area);

        // Render search box
        let search_text = format!("Filter: {}", self.query);
        let search = Paragraph::new(search_text)
            .style(Style::default())
            .block(Block::default().borders(Borders::BOTTOM));
        frame.render_widget(search, chunks[0]);

        // Render skill list
        let items: Vec<ListItem> = self
            .filtered
            .iter()
            .filter_map(|&idx| self.skills.get(idx))
            .map(|skill| {
                let line = Line::from(vec![
                    Span::styled(
                        format!("${}", skill.name),
                        Style::default()
                            .fg(Color::Green)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::raw(" - "),
                    Span::styled(&skill.description, Style::default().fg(Color::Gray)),
                    Span::raw(" "),
                    Span::styled(
                        format!("[{}]", skill.scope),
                        Style::default().fg(Color::DarkGray),
                    ),
                ]);
                ListItem::new(line)
            })
            .collect();

        let list = List::new(items)
            .highlight_style(
                Style::default()
                    .bg(Color::DarkGray)
                    .add_modifier(Modifier::BOLD),
            )
            .highlight_symbol("> ");

        frame.render_stateful_widget(list, chunks[1], &mut self.list_state);
    }
}

/// Simple fuzzy matching.
fn fuzzy_match(haystack: &str, needle: &str) -> bool {
    let haystack = haystack.to_lowercase();
    let needle = needle.to_lowercase();

    if needle.is_empty() {
        return true;
    }

    let mut needle_chars = needle.chars().peekable();
    for c in haystack.chars() {
        if let Some(&nc) = needle_chars.peek() {
            if c == nc {
                needle_chars.next();
            }
        }
        if needle_chars.peek().is_none() {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fuzzy_match() {
        assert!(fuzzy_match("browser", "br"));
        assert!(fuzzy_match("browser", "bsr"));
        assert!(fuzzy_match("Browser", "browser"));
        assert!(!fuzzy_match("browser", "xyz"));
        assert!(fuzzy_match("anything", ""));
    }

    #[test]
    fn test_skill_picker_navigation() {
        let mut picker = SkillPicker::new();
        picker.set_skills(vec![
            SkillEntry {
                name: "browser".to_string(),
                description: "Browse the web".to_string(),
                scope: "user".to_string(),
            },
            SkillEntry {
                name: "git".to_string(),
                description: "Git operations".to_string(),
                scope: "system".to_string(),
            },
        ]);

        picker.show();
        assert_eq!(picker.list_state.selected(), Some(0));

        picker.select_next();
        assert_eq!(picker.list_state.selected(), Some(1));

        picker.select_next();
        assert_eq!(picker.list_state.selected(), Some(0)); // Wrap around

        picker.select_previous();
        assert_eq!(picker.list_state.selected(), Some(1)); // Wrap around
    }

    #[test]
    fn test_skill_picker_filter() {
        let mut picker = SkillPicker::new();
        picker.set_skills(vec![
            SkillEntry {
                name: "browser".to_string(),
                description: "Browse the web".to_string(),
                scope: "user".to_string(),
            },
            SkillEntry {
                name: "git".to_string(),
                description: "Git operations".to_string(),
                scope: "system".to_string(),
            },
        ]);

        picker.show();
        assert_eq!(picker.filtered.len(), 2);

        picker.on_char('g');
        picker.on_char('i');
        assert_eq!(picker.filtered.len(), 1);
        assert_eq!(picker.get_selected(), Some("$git".to_string()));
    }
}
