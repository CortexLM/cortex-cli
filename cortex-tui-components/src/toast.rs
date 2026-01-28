//! Toast notification component.

use cortex_core::style::{ERROR, INFO, SUCCESS, SURFACE_1, TEXT, WARNING};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::Widget;
use std::time::{Duration, Instant};

/// Toast severity level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ToastLevel {
    #[default]
    Info,
    Success,
    Warning,
    Error,
}

impl ToastLevel {
    /// Get the color for this level.
    pub fn color(&self) -> ratatui::style::Color {
        match self {
            ToastLevel::Info => INFO,
            ToastLevel::Success => SUCCESS,
            ToastLevel::Warning => WARNING,
            ToastLevel::Error => ERROR,
        }
    }

    /// Get the icon for this level.
    pub fn icon(&self) -> &'static str {
        match self {
            ToastLevel::Info => "[i]",
            ToastLevel::Success => "[+]",
            ToastLevel::Warning => "[!]",
            ToastLevel::Error => "[x]",
        }
    }
}

/// A single toast notification.
#[derive(Debug, Clone)]
pub struct Toast {
    /// Message text
    pub message: String,
    /// Severity level
    pub level: ToastLevel,
    /// When the toast was created
    pub created_at: Instant,
    /// How long to show the toast
    pub duration: Duration,
}

impl Toast {
    /// Create a new toast.
    pub fn new(message: impl Into<String>, level: ToastLevel) -> Self {
        Self {
            message: message.into(),
            level,
            created_at: Instant::now(),
            duration: Duration::from_secs(3),
        }
    }

    /// Create an info toast.
    pub fn info(message: impl Into<String>) -> Self {
        Self::new(message, ToastLevel::Info)
    }

    /// Create a success toast.
    pub fn success(message: impl Into<String>) -> Self {
        Self::new(message, ToastLevel::Success)
    }

    /// Create a warning toast.
    pub fn warning(message: impl Into<String>) -> Self {
        Self::new(message, ToastLevel::Warning)
    }

    /// Create an error toast.
    pub fn error(message: impl Into<String>) -> Self {
        Self::new(message, ToastLevel::Error)
    }

    /// Set the duration.
    pub fn with_duration(mut self, duration: Duration) -> Self {
        self.duration = duration;
        self
    }

    /// Check if the toast has expired.
    pub fn is_expired(&self) -> bool {
        self.created_at.elapsed() >= self.duration
    }

    /// Get remaining time as a ratio (0.0 to 1.0).
    pub fn remaining_ratio(&self) -> f32 {
        let elapsed = self.created_at.elapsed();
        if elapsed >= self.duration {
            0.0
        } else {
            1.0 - (elapsed.as_secs_f32() / self.duration.as_secs_f32())
        }
    }
}

impl Widget for &Toast {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.height == 0 || area.width < 10 {
            return;
        }

        // Background
        for x in area.x..area.right() {
            if let Some(cell) = buf.cell_mut((x, area.y)) {
                cell.set_bg(SURFACE_1);
            }
        }

        let icon_style = Style::default().fg(self.level.color()).bg(SURFACE_1);
        let text_style = Style::default().fg(TEXT).bg(SURFACE_1);

        buf.set_string(area.x + 1, area.y, self.level.icon(), icon_style);
        buf.set_string(area.x + 5, area.y, &self.message, text_style);
    }
}

/// Manages multiple toast notifications.
#[derive(Debug, Default)]
pub struct ToastManager {
    toasts: Vec<Toast>,
    max_visible: usize,
}

impl ToastManager {
    /// Create a new toast manager.
    pub fn new() -> Self {
        Self {
            toasts: Vec::new(),
            max_visible: 3,
        }
    }

    /// Add a toast.
    pub fn push(&mut self, toast: Toast) {
        self.toasts.push(toast);
    }

    /// Remove expired toasts.
    pub fn cleanup(&mut self) {
        self.toasts.retain(|t| !t.is_expired());
    }

    /// Get visible toasts.
    pub fn visible(&self) -> &[Toast] {
        let start = self.toasts.len().saturating_sub(self.max_visible);
        &self.toasts[start..]
    }

    /// Check if there are any toasts.
    pub fn is_empty(&self) -> bool {
        self.toasts.is_empty()
    }

    /// Clear all toasts.
    pub fn clear(&mut self) {
        self.toasts.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_toast_levels() {
        let info = Toast::info("Info message");
        assert_eq!(info.level, ToastLevel::Info);

        let error = Toast::error("Error message");
        assert_eq!(error.level, ToastLevel::Error);
    }

    #[test]
    fn test_toast_expiry() {
        let toast = Toast::info("Test").with_duration(Duration::from_millis(1));
        std::thread::sleep(Duration::from_millis(5));
        assert!(toast.is_expired());
    }

    #[test]
    fn test_toast_manager() {
        let mut manager = ToastManager::new();
        assert!(manager.is_empty());

        manager.push(Toast::info("Test 1"));
        manager.push(Toast::info("Test 2"));

        assert!(!manager.is_empty());
        assert_eq!(manager.visible().len(), 2);
    }
}
