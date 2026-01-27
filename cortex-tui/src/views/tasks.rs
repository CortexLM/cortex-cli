//! Tasks view for monitoring background agents.
//!
//! Provides a TUI interface for viewing and managing background agent tasks,
//! displaying status, progress, and allowing interaction with running agents.

use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Cell, Paragraph, Row, Table, TableState},
};
use std::time::Duration;

/// Status of a background task for display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskStatus {
    /// Task is running.
    Running,
    /// Task completed successfully.
    Completed,
    /// Task failed.
    Failed,
    /// Task was cancelled.
    Cancelled,
}

impl TaskStatus {
    /// Get the display badge for this status.
    pub fn badge(&self) -> Span<'static> {
        match self {
            TaskStatus::Running => Span::styled(
                "● Running",
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            ),
            TaskStatus::Completed => Span::styled(
                "✓ Done",
                Style::default()
                    .fg(Color::Green)
                    .add_modifier(Modifier::BOLD),
            ),
            TaskStatus::Failed => Span::styled(
                "✗ Failed",
                Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
            ),
            TaskStatus::Cancelled => Span::styled("○ Cancelled", Style::default().fg(Color::Gray)),
        }
    }

    /// Get the color for this status.
    pub fn color(&self) -> Color {
        match self {
            TaskStatus::Running => Color::Yellow,
            TaskStatus::Completed => Color::Green,
            TaskStatus::Failed => Color::Red,
            TaskStatus::Cancelled => Color::Gray,
        }
    }
}

/// Information about a task for display in the tasks view.
#[derive(Debug, Clone)]
pub struct TaskDisplay {
    /// Unique task ID.
    pub id: String,
    /// Task description/name.
    pub task: String,
    /// Current status.
    pub status: TaskStatus,
    /// Duration since start.
    pub duration: Duration,
    /// Tokens used so far.
    pub tokens_used: u64,
    /// Current progress message.
    pub progress_message: Option<String>,
    /// Progress percentage (0-100).
    pub progress_percent: Option<u8>,
    /// Agent type.
    pub agent_type: String,
}

impl TaskDisplay {
    /// Create a new task display.
    pub fn new(id: impl Into<String>, task: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            task: task.into(),
            status: TaskStatus::Running,
            duration: Duration::ZERO,
            tokens_used: 0,
            progress_message: None,
            progress_percent: None,
            agent_type: "general".to_string(),
        }
    }

    /// Format the duration for display.
    pub fn duration_display(&self) -> String {
        let secs = self.duration.as_secs();
        if secs < 60 {
            format!("{}s", secs)
        } else if secs < 3600 {
            format!("{}m {}s", secs / 60, secs % 60)
        } else {
            format!("{}h {}m", secs / 3600, (secs % 3600) / 60)
        }
    }

    /// Get a short ID for display (first 8 chars).
    pub fn short_id(&self) -> String {
        self.id.chars().take(8).collect()
    }
}

/// View for displaying background tasks.
pub struct TasksView {
    /// List of tasks to display.
    tasks: Vec<TaskDisplay>,
    /// Currently selected task index.
    selected: usize,
    /// Table state for scrolling.
    table_state: TableState,
    /// Whether the view is focused.
    focused: bool,
}

impl TasksView {
    /// Create a new tasks view.
    pub fn new() -> Self {
        Self {
            tasks: Vec::new(),
            selected: 0,
            table_state: TableState::default(),
            focused: false,
        }
    }

    /// Update the tasks list.
    pub fn update_tasks(&mut self, tasks: Vec<TaskDisplay>) {
        self.tasks = tasks;
        // Ensure selection is valid
        if !self.tasks.is_empty() && self.selected >= self.tasks.len() {
            self.selected = self.tasks.len() - 1;
        }
        self.table_state.select(if self.tasks.is_empty() {
            None
        } else {
            Some(self.selected)
        });
    }

    /// Get the currently selected task.
    pub fn selected_task(&self) -> Option<&TaskDisplay> {
        if self.tasks.is_empty() {
            None
        } else {
            self.tasks.get(self.selected)
        }
    }

    /// Get the selected task ID.
    pub fn selected_id(&self) -> Option<&str> {
        self.selected_task().map(|t| t.id.as_str())
    }

    /// Move selection up.
    pub fn select_previous(&mut self) {
        if !self.tasks.is_empty() {
            self.selected = self.selected.saturating_sub(1);
            self.table_state.select(Some(self.selected));
        }
    }

    /// Move selection down.
    pub fn select_next(&mut self) {
        if !self.tasks.is_empty() {
            self.selected = (self.selected + 1).min(self.tasks.len() - 1);
            self.table_state.select(Some(self.selected));
        }
    }

    /// Set focus state.
    pub fn set_focused(&mut self, focused: bool) {
        self.focused = focused;
    }

    /// Check if there are any running tasks.
    pub fn has_running_tasks(&self) -> bool {
        self.tasks.iter().any(|t| t.status == TaskStatus::Running)
    }

    /// Get the count of running tasks.
    pub fn running_count(&self) -> usize {
        self.tasks
            .iter()
            .filter(|t| t.status == TaskStatus::Running)
            .count()
    }

    /// Get total task count.
    pub fn total_count(&self) -> usize {
        self.tasks.len()
    }

    /// Render the tasks view.
    pub fn render(&mut self, frame: &mut Frame, area: Rect) {
        // Split area into header and table
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3), // Header
                Constraint::Min(0),    // Table
            ])
            .split(area);

        // Render header
        self.render_header(frame, chunks[0]);

        // Render table
        self.render_table(frame, chunks[1]);
    }

    /// Render the header section.
    fn render_header(&self, frame: &mut Frame, area: Rect) {
        let running = self.running_count();
        let total = self.total_count();

        let header_text = if total == 0 {
            Line::from(vec![
                Span::raw("No background tasks. Press "),
                Span::styled(
                    "Ctrl+B",
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::raw(" to run current prompt in background."),
            ])
        } else {
            Line::from(vec![
                Span::styled(
                    format!("{}", running),
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::raw(" running, "),
                Span::styled(
                    format!("{}", total),
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::raw(" total tasks. "),
                Span::styled("[↑↓]", Style::default().fg(Color::DarkGray)),
                Span::raw(" navigate, "),
                Span::styled("[c]", Style::default().fg(Color::DarkGray)),
                Span::raw(" cancel, "),
                Span::styled("[Enter]", Style::default().fg(Color::DarkGray)),
                Span::raw(" view details"),
            ])
        };

        let header = Paragraph::new(header_text).block(
            Block::default()
                .borders(Borders::ALL)
                .title(" Background Tasks ")
                .border_style(if self.focused {
                    Style::default().fg(Color::Cyan)
                } else {
                    Style::default().fg(Color::DarkGray)
                }),
        );

        frame.render_widget(header, area);
    }

    /// Render the tasks table.
    fn render_table(&mut self, frame: &mut Frame, area: Rect) {
        if self.tasks.is_empty() {
            let empty_msg = Paragraph::new("No tasks to display")
                .style(Style::default().fg(Color::DarkGray))
                .block(Block::default().borders(Borders::ALL));
            frame.render_widget(empty_msg, area);
            return;
        }

        // Create header row
        let header_cells = ["ID", "Status", "Task", "Duration", "Tokens", "Progress"]
            .iter()
            .map(|h| {
                Cell::from(*h).style(
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                )
            });
        let header = Row::new(header_cells).height(1).bottom_margin(1);

        // Create data rows
        let rows: Vec<Row> = self
            .tasks
            .iter()
            .map(|task| {
                let cells = vec![
                    Cell::from(task.short_id()),
                    Cell::from(task.status.badge()),
                    Cell::from(truncate(&task.task, 40)),
                    Cell::from(task.duration_display()),
                    Cell::from(format!("{}", task.tokens_used)),
                    Cell::from(
                        task.progress_message
                            .as_ref()
                            .map(|m| truncate(m, 30))
                            .unwrap_or_else(|| "-".to_string()),
                    ),
                ];
                Row::new(cells).height(1)
            })
            .collect();

        // Create table
        let table = Table::new(
            rows,
            [
                Constraint::Length(10),     // ID
                Constraint::Length(12),     // Status
                Constraint::Percentage(35), // Task
                Constraint::Length(10),     // Duration
                Constraint::Length(8),      // Tokens
                Constraint::Percentage(25), // Progress
            ],
        )
        .header(header)
        .block(Block::default().borders(Borders::ALL))
        .row_highlight_style(
            Style::default()
                .bg(Color::DarkGray)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("> ");

        frame.render_stateful_widget(table, area, &mut self.table_state);
    }
}

impl Default for TasksView {
    fn default() -> Self {
        Self::new()
    }
}

/// Truncate a string for display.
fn truncate(s: &str, max_len: usize) -> String {
    if s.len() <= max_len {
        s.to_string()
    } else {
        format!("{}…", &s[..max_len.saturating_sub(1)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_task_status_badge() {
        let running = TaskStatus::Running;
        let badge = running.badge();
        // Badge should contain "Running"
        assert!(badge.content.contains("Running"));

        let completed = TaskStatus::Completed;
        let badge = completed.badge();
        assert!(badge.content.contains("Done"));
    }

    #[test]
    fn test_task_display_duration() {
        let mut task = TaskDisplay::new("test-id", "Test task");

        task.duration = Duration::from_secs(30);
        assert_eq!(task.duration_display(), "30s");

        task.duration = Duration::from_secs(90);
        assert_eq!(task.duration_display(), "1m 30s");

        task.duration = Duration::from_secs(3700);
        assert_eq!(task.duration_display(), "1h 1m");
    }

    #[test]
    fn test_task_display_short_id() {
        let task = TaskDisplay::new("12345678-abcd-efgh-ijkl", "Test task");
        assert_eq!(task.short_id(), "12345678");
    }

    #[test]
    fn test_tasks_view_selection() {
        let mut view = TasksView::new();

        let tasks = vec![
            TaskDisplay::new("1", "Task 1"),
            TaskDisplay::new("2", "Task 2"),
            TaskDisplay::new("3", "Task 3"),
        ];
        view.update_tasks(tasks);

        assert_eq!(view.selected, 0);

        view.select_next();
        assert_eq!(view.selected, 1);

        view.select_next();
        assert_eq!(view.selected, 2);

        view.select_next(); // Should stay at 2
        assert_eq!(view.selected, 2);

        view.select_previous();
        assert_eq!(view.selected, 1);
    }

    #[test]
    fn test_tasks_view_running_count() {
        let mut view = TasksView::new();

        let mut task1 = TaskDisplay::new("1", "Task 1");
        task1.status = TaskStatus::Running;

        let mut task2 = TaskDisplay::new("2", "Task 2");
        task2.status = TaskStatus::Completed;

        let mut task3 = TaskDisplay::new("3", "Task 3");
        task3.status = TaskStatus::Running;

        view.update_tasks(vec![task1, task2, task3]);

        assert_eq!(view.running_count(), 2);
        assert!(view.has_running_tasks());
    }

    #[test]
    fn test_truncate() {
        assert_eq!(truncate("short", 10), "short");
        assert_eq!(truncate("this is a long string", 10), "this is a…");
    }
}
