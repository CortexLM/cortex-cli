//! Loading spinner widgets with various styles.
//!
//! Provides spinner widgets for displaying loading states, progress indicators,
//! and AI thinking animations. All spinners integrate with the Cortex animation
//! system for smooth 120 FPS rendering.
//!
//! ## Available Widgets
//!
//! - [`SpinnerWidget`] - Basic spinner with optional label
//! - [`StatusSpinner`] - Spinner with status text and elapsed time
//! - [`ProgressSpinner`] - Spinner with progress indication (current/total)
//! - [`ThinkingIndicator`] - Pulsing spinner for AI thinking state (with "Thinking..." label)
//! - [`ToolIndicator`] - Spinner with tool name and elapsed time
//! - [`StreamingIndicator`] - Wave animation with token count
//! - [`ApprovalIndicator`] - Pulsing spinner with "Awaiting approval..." label

use crate::animation::{ElapsedTimer, Pulse, Spinner, TokenCounter, interpolate_color};
use crate::style::{
    BLUE, CYAN_PRIMARY, CortexStyle, ELECTRIC_BLUE, ORANGE, TEXT, TEXT_DIM, TEXT_MUTED,
};
use ratatui::prelude::*;
use ratatui::widgets::Widget;
use std::time::Instant;

// ============================================================
// SPINNER WIDGET
// ============================================================

/// A basic loading spinner widget with optional label.
///
/// Renders the current frame of a [`Spinner`] animation with optional
/// accompanying text.
///
/// # Example
/// ```
/// use cortex_engine::animation::Spinner;
/// use cortex_engine::widgets::SpinnerWidget;
/// use ratatui::style::{Style, Color};
///
/// let mut spinner = Spinner::dots();
/// spinner.tick();
///
/// let widget = SpinnerWidget::new(&spinner)
///     .label("Loading...")
///     .style(Style::default().fg(Color::Yellow));
/// ```
pub struct SpinnerWidget<'a> {
    spinner: &'a Spinner,
    label: Option<&'a str>,
    style: Style,
}

impl<'a> SpinnerWidget<'a> {
    /// Creates a new spinner widget.
    ///
    /// # Arguments
    /// * `spinner` - Reference to the spinner animation state
    pub fn new(spinner: &'a Spinner) -> Self {
        Self {
            spinner,
            label: None,
            style: Style::default().fg(ORANGE),
        }
    }

    /// Sets the label to display after the spinner.
    ///
    /// # Arguments
    /// * `label` - Text to display after the spinner character
    pub fn label(mut self, label: &'a str) -> Self {
        self.label = Some(label);
        self
    }

    /// Sets the style for the spinner and label.
    ///
    /// # Arguments
    /// * `style` - Style to apply to both spinner and label
    pub fn style(mut self, style: Style) -> Self {
        self.style = style;
        self
    }
}

impl Widget for SpinnerWidget<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.width == 0 || area.height == 0 {
            return;
        }

        let spinner_char = self.spinner.current();

        let text = if let Some(label) = self.label {
            format!("{} {}", spinner_char, label)
        } else {
            spinner_char.to_string()
        };

        // Render the text with style, truncating if necessary
        let max_width = area.width as usize;
        let display_text: String = text.chars().take(max_width).collect();

        buf.set_string(area.x, area.y, &display_text, self.style);
    }
}

// ============================================================
// STATUS SPINNER
// ============================================================

/// A spinner with status text and optional elapsed time display.
///
/// Renders a spinner with a main status message, optional detail line,
/// and optional elapsed time counter.
///
/// # Example
/// ```
/// use cortex_engine::animation::Spinner;
/// use cortex_engine::widgets::StatusSpinner;
/// use std::time::Instant;
///
/// let mut spinner = Spinner::dots();
/// let start = Instant::now();
///
/// let widget = StatusSpinner::new(&spinner, "Loading model...")
///     .detail("Connecting to API")
///     .with_timer(start);
/// ```
///
/// # Output Format
/// ```text
/// * Loading model...          [2.3s]
///   Connecting to API
/// ```
pub struct StatusSpinner<'a> {
    spinner: &'a Spinner,
    status: &'a str,
    detail: Option<&'a str>,
    start_time: Option<Instant>,
}

impl<'a> StatusSpinner<'a> {
    /// Creates a new status spinner.
    ///
    /// # Arguments
    /// * `spinner` - Reference to the spinner animation state
    /// * `status` - Main status message to display
    pub fn new(spinner: &'a Spinner, status: &'a str) -> Self {
        Self {
            spinner,
            status,
            detail: None,
            start_time: None,
        }
    }

    /// Sets the detail text to display below the status.
    ///
    /// # Arguments
    /// * `detail` - Secondary detail text
    pub fn detail(mut self, detail: &'a str) -> Self {
        self.detail = Some(detail);
        self
    }

    /// Enables the elapsed time display.
    ///
    /// # Arguments
    /// * `start` - The instant when the operation started
    pub fn with_timer(mut self, start: Instant) -> Self {
        self.start_time = Some(start);
        self
    }
}

impl Widget for StatusSpinner<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.width == 0 || area.height == 0 {
            return;
        }

        let spinner_char = self.spinner.current();
        let spinner_style = Style::default().fg(ORANGE);
        let status_style = Style::default().fg(TEXT);
        let timer_style = Style::default().fg(TEXT_MUTED);
        let detail_style = Style::default().fg(TEXT_DIM);

        // Calculate timer string if we have a start time
        let timer_str = self.start_time.map(|start| {
            let elapsed = start.elapsed();
            format!("[{:.1}s]", elapsed.as_secs_f64())
        });

        // Calculate the timer width for right-alignment
        let timer_width = timer_str.as_ref().map(|s| s.len()).unwrap_or(0);

        // First line: "{spinner} {status}          [{time}]"
        let mut x = area.x;

        // Render spinner character
        buf.set_string(x, area.y, spinner_char, spinner_style);
        x += spinner_char.chars().count() as u16;

        // Render space
        buf.set_string(x, area.y, " ", status_style);
        x += 1;

        // Calculate available width for status
        let available_for_status = if timer_width > 0 {
            area.width
                .saturating_sub(x - area.x + timer_width as u16 + 1)
        } else {
            area.width.saturating_sub(x - area.x)
        };

        // Render status (truncate if necessary)
        let status_display: String = self
            .status
            .chars()
            .take(available_for_status as usize)
            .collect();
        buf.set_string(x, area.y, &status_display, status_style);

        // Render timer at the right edge
        if let Some(ref timer) = timer_str {
            let timer_x = area.x + area.width - timer.len() as u16;
            buf.set_string(timer_x, area.y, timer, timer_style);
        }

        // Second line: detail (indented to align with status)
        if let Some(detail) = self.detail {
            if area.height > 1 {
                // Indent with 2 spaces (to align with status after spinner + space)
                let indent = "  ";
                let detail_x = area.x;
                let available_width = area.width as usize;

                let detail_display: String = format!("{}{}", indent, detail)
                    .chars()
                    .take(available_width)
                    .collect();

                buf.set_string(detail_x, area.y + 1, &detail_display, detail_style);
            }
        }
    }
}

// ============================================================
// PROGRESS SPINNER
// ============================================================

/// A spinner with progress indication (current/total).
///
/// Displays a spinner with a label and numeric progress counter.
///
/// # Example
/// ```
/// use cortex_engine::animation::Spinner;
/// use cortex_engine::widgets::ProgressSpinner;
///
/// let mut spinner = Spinner::dots();
///
/// let widget = ProgressSpinner::new(&spinner, "Processing files...", 42, 100);
/// ```
///
/// # Output Format
/// ```text
/// * Processing files... (42/100)
/// ```
pub struct ProgressSpinner<'a> {
    spinner: &'a Spinner,
    label: &'a str,
    current: u64,
    total: u64,
}

impl<'a> ProgressSpinner<'a> {
    /// Creates a new progress spinner.
    ///
    /// # Arguments
    /// * `spinner` - Reference to the spinner animation state
    /// * `label` - Label to display after the spinner
    /// * `current` - Current progress value
    /// * `total` - Total progress value
    pub fn new(spinner: &'a Spinner, label: &'a str, current: u64, total: u64) -> Self {
        Self {
            spinner,
            label,
            current,
            total,
        }
    }
}

impl Widget for ProgressSpinner<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.width == 0 || area.height == 0 {
            return;
        }

        let spinner_char = self.spinner.current();
        let spinner_style = Style::default().fg(ORANGE);
        let label_style = Style::default().fg(TEXT);
        let progress_style = Style::default().fg(BLUE);

        let mut x = area.x;

        // Render spinner character
        buf.set_string(x, area.y, spinner_char, spinner_style);
        x += spinner_char.chars().count() as u16;

        // Render space
        buf.set_string(x, area.y, " ", label_style);
        x += 1;

        // Render label
        let label_display: String = self.label.chars().collect();
        buf.set_string(x, area.y, &label_display, label_style);
        x += label_display.chars().count() as u16;

        // Render space before progress
        buf.set_string(x, area.y, " ", label_style);
        x += 1;

        // Render progress counter
        let progress_str = format!("({}/{})", self.current, self.total);

        // Check if we have enough space
        let remaining_width = area.width.saturating_sub(x - area.x) as usize;
        if progress_str.len() <= remaining_width {
            buf.set_string(x, area.y, &progress_str, progress_style);
        } else if remaining_width > 3 {
            // Truncate with ellipsis if not enough space
            let truncated: String = progress_str.chars().take(remaining_width - 3).collect();
            buf.set_string(x, area.y, &format!("{}...", truncated), progress_style);
        }
    }
}

// ============================================================
// THINKING INDICATOR
// ============================================================

/// A pulsing spinner indicator for AI thinking state.
///
/// Combines a spinner with optional pulse animation to create
/// a visually engaging "AI is thinking" indicator. The color
/// pulses through the brain color palette when a pulse is provided.
/// Now includes a "Thinking..." label by default.
///
/// # Example
/// ```
/// use cortex_engine::animation::{Spinner, Pulse};
/// use cortex_engine::widgets::ThinkingIndicator;
///
/// let mut spinner = Spinner::dots();
/// let mut pulse = Pulse::new(1500);
///
/// let widget = ThinkingIndicator::new(&spinner)
///     .with_pulse(&pulse)
///     .label("Processing...");
/// ```
///
/// # Output Format
/// ```text
/// * Thinking...
/// ```
pub struct ThinkingIndicator<'a> {
    spinner: &'a Spinner,
    pulse: Option<&'a Pulse>,
    label: Option<&'a str>,
}

impl<'a> ThinkingIndicator<'a> {
    /// Creates a new thinking indicator.
    ///
    /// # Arguments
    /// * `spinner` - Reference to the spinner animation state
    pub fn new(spinner: &'a Spinner) -> Self {
        Self {
            spinner,
            pulse: None,
            label: None,
        }
    }

    /// Adds a pulse animation for color cycling.
    ///
    /// When a pulse is provided, the spinner color will cycle through
    /// the Ocean/Cyan color palette (CYAN_PRIMARY -> ELECTRIC_BLUE).
    ///
    /// # Arguments
    /// * `pulse` - Reference to the pulse animation state
    pub fn with_pulse(mut self, pulse: &'a Pulse) -> Self {
        self.pulse = Some(pulse);
        self
    }

    /// Sets a custom label (default: "Thinking...").
    ///
    /// # Arguments
    /// * `label` - Custom label text
    pub fn label(mut self, label: &'a str) -> Self {
        self.label = Some(label);
        self
    }
}

impl Widget for ThinkingIndicator<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.width == 0 || area.height == 0 {
            return;
        }

        let spinner_char = self.spinner.current();

        // Determine the style based on whether we have a pulse
        let style = if let Some(pulse) = self.pulse {
            // Use brain pulse color interpolation
            CortexStyle::brain_pulse(pulse.intensity())
        } else {
            // Default to orange (thinking color)
            Style::default().fg(ORANGE)
        };

        // Render spinner with "Thinking..." label
        let label = self.label.unwrap_or("Thinking...");
        let text = format!("{} {}", spinner_char, label);
        let max_width = area.width as usize;
        let display_text: String = text.chars().take(max_width).collect();

        buf.set_string(area.x, area.y, &display_text, style);
    }
}

// ============================================================
// TOOL INDICATOR
// ============================================================

/// A spinner indicator for tool execution with tool name and elapsed time.
///
/// Displays a fast-spinning indicator with the tool name and elapsed time,
/// ideal for showing active tool execution.
///
/// # Example
/// ```
/// use cortex_engine::widgets::ToolIndicator;
///
/// let indicator = ToolIndicator::new("file_search");
/// // Later: indicator.tick();
/// ```
///
/// # Output Format
/// ```text
/// * Running file_search... (1.2s)
/// ```
pub struct ToolIndicator {
    spinner: Spinner,
    tool_name: String,
    timer: ElapsedTimer,
}

impl ToolIndicator {
    /// Creates a new tool indicator with the specified tool name.
    ///
    /// # Arguments
    /// * `tool_name` - Name of the tool being executed
    pub fn new(tool_name: &str) -> Self {
        Self {
            spinner: Spinner::tool(),
            tool_name: tool_name.to_string(),
            timer: ElapsedTimer::new(),
        }
    }

    /// Advances the spinner animation.
    pub fn tick(&mut self) {
        self.spinner.tick();
    }

    /// Resets the timer.
    pub fn reset_timer(&mut self) {
        self.timer.reset();
    }

    /// Returns the elapsed time.
    pub fn elapsed(&self) -> std::time::Duration {
        self.timer.elapsed()
    }

    /// Returns the tool name.
    pub fn tool_name(&self) -> &str {
        &self.tool_name
    }
}

impl Widget for &ToolIndicator {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.width == 0 || area.height == 0 {
            return;
        }

        let spinner_char = self.spinner.frame();
        let spinner_style = Style::default().fg(CYAN_PRIMARY);
        let text_style = Style::default().fg(TEXT);
        let timer_style = Style::default().fg(TEXT_MUTED);

        let mut x = area.x;

        // Render spinner character
        buf.set_string(x, area.y, spinner_char, spinner_style);
        x += spinner_char.chars().count() as u16;

        // Render " Running "
        let running_text = " Running ";
        buf.set_string(x, area.y, running_text, text_style);
        x += running_text.len() as u16;

        // Render tool name
        buf.set_string(x, area.y, &self.tool_name, spinner_style);
        x += self.tool_name.chars().count() as u16;

        // Render "..."
        buf.set_string(x, area.y, "... ", text_style);
        x += 4;

        // Render timer
        let timer_str = self.timer.render_bracketed();
        let remaining_width = area.width.saturating_sub(x - area.x) as usize;
        if timer_str.len() <= remaining_width {
            buf.set_string(x, area.y, &timer_str, timer_style);
        }
    }
}

// ============================================================
// STREAMING INDICATOR
// ============================================================

/// A wave animation indicator for streaming responses with token count.
///
/// Displays a flowing wave animation with optional token count display,
/// ideal for showing active streaming from an AI model.
///
/// # Example
/// ```
/// use cortex_engine::widgets::StreamingIndicator;
///
/// let mut indicator = StreamingIndicator::new();
/// indicator.add_tokens(100);
/// // Later: indicator.tick();
/// ```
///
/// # Output Format
/// ```text
/// * Streaming... (1.2k tokens)
/// ```
pub struct StreamingIndicator {
    spinner: Spinner,
    token_counter: TokenCounter,
    pulse: Pulse,
}

impl StreamingIndicator {
    /// Creates a new streaming indicator.
    pub fn new() -> Self {
        Self {
            spinner: Spinner::streaming(),
            token_counter: TokenCounter::new(),
            pulse: Pulse::new(1500),
        }
    }

    /// Creates a streaming indicator with a max token limit.
    pub fn with_max_tokens(max: u64) -> Self {
        Self {
            spinner: Spinner::streaming(),
            token_counter: TokenCounter::new().with_max(max),
            pulse: Pulse::new(1500),
        }
    }

    /// Advances the animation.
    pub fn tick(&mut self) {
        self.spinner.tick();
        self.pulse.tick();
    }

    /// Adds tokens to the counter.
    pub fn add_tokens(&mut self, count: u64) {
        self.token_counter.add_output(count);
    }

    /// Returns the total token count.
    pub fn token_count(&self) -> u64 {
        self.token_counter.total()
    }

    /// Resets the token counter.
    pub fn reset(&mut self) {
        self.token_counter.reset();
    }
}

impl Default for StreamingIndicator {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for &StreamingIndicator {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.width == 0 || area.height == 0 {
            return;
        }

        let spinner_char = self.spinner.frame();
        // Use pulsing color from Ocean/Cyan palette
        let pulse_color = interpolate_color(CYAN_PRIMARY, ELECTRIC_BLUE, self.pulse.intensity());
        let spinner_style = Style::default().fg(pulse_color);
        let text_style = Style::default().fg(TEXT);
        let token_style = Style::default().fg(TEXT_DIM);

        let mut x = area.x;

        // Render spinner character
        buf.set_string(x, area.y, spinner_char, spinner_style);
        x += spinner_char.chars().count() as u16;

        // Render " Streaming..."
        let streaming_text = " Streaming...";
        buf.set_string(x, area.y, streaming_text, text_style);
        x += streaming_text.len() as u16;

        // Render token count if any tokens
        if self.token_counter.total() > 0 {
            let token_str = format!(" ({})", self.token_counter.render());
            let remaining_width = area.width.saturating_sub(x - area.x) as usize;
            if token_str.len() <= remaining_width {
                buf.set_string(x, area.y, &token_str, token_style);
            }
        }
    }
}

// ============================================================
// APPROVAL INDICATOR
// ============================================================

/// A pulsing indicator for awaiting user approval.
///
/// Displays a slow-pulsing spinner with "Awaiting approval..." text,
/// ideal for showing that user input is required.
///
/// # Example
/// ```
/// use cortex_engine::widgets::ApprovalIndicator;
///
/// let mut indicator = ApprovalIndicator::new();
/// // Later: indicator.tick();
/// ```
///
/// # Output Format
/// ```text
/// * Awaiting approval...
/// ```
pub struct ApprovalIndicator {
    spinner: Spinner,
    pulse: Pulse,
    message: String,
}

impl ApprovalIndicator {
    /// Creates a new approval indicator with default message.
    pub fn new() -> Self {
        Self {
            spinner: Spinner::approval(),
            pulse: Pulse::new(2000), // Slow pulse for attention
            message: "Awaiting approval...".to_string(),
        }
    }

    /// Creates an approval indicator with a custom message.
    pub fn with_message(message: &str) -> Self {
        Self {
            spinner: Spinner::approval(),
            pulse: Pulse::new(2000),
            message: message.to_string(),
        }
    }

    /// Advances the animation.
    pub fn tick(&mut self) {
        self.spinner.tick();
        self.pulse.tick();
    }

    /// Returns the current message.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Sets a new message.
    pub fn set_message(&mut self, message: &str) {
        self.message = message.to_string();
    }
}

impl Default for ApprovalIndicator {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for &ApprovalIndicator {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.width == 0 || area.height == 0 {
            return;
        }

        let spinner_char = self.spinner.frame();
        // Use pulsing color - brighter at high intensity for attention
        let pulse_color = interpolate_color(CYAN_PRIMARY, ELECTRIC_BLUE, self.pulse.intensity());
        let spinner_style = Style::default().fg(pulse_color);
        let text_style = Style::default().fg(TEXT);

        let mut x = area.x;

        // Render spinner character
        buf.set_string(x, area.y, spinner_char, spinner_style);
        x += spinner_char.chars().count() as u16;

        // Render space and message
        let message_text = format!(" {}", self.message);
        let remaining_width = area.width.saturating_sub(x - area.x) as usize;
        let display_text: String = message_text.chars().take(remaining_width).collect();
        buf.set_string(x, area.y, &display_text, text_style);
    }
}

// ============================================================
// TESTS
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;

    fn create_test_buffer(width: u16, height: u16) -> Buffer {
        Buffer::empty(Rect::new(0, 0, width, height))
    }

    #[test]
    fn test_spinner_widget_new() {
        let spinner = Spinner::dots();
        let widget = SpinnerWidget::new(&spinner);
        assert!(widget.label.is_none());
    }

    #[test]
    fn test_spinner_widget_with_label() {
        let spinner = Spinner::dots();
        let widget = SpinnerWidget::new(&spinner).label("Loading...");
        assert_eq!(widget.label, Some("Loading..."));
    }

    #[test]
    fn test_spinner_widget_render() {
        let spinner = Spinner::dots();
        let widget = SpinnerWidget::new(&spinner).label("Test");

        let mut buf = create_test_buffer(20, 1);
        let area = Rect::new(0, 0, 20, 1);
        widget.render(area, &mut buf);

        // Check that something was rendered (spinner char + space + label)
        let content: String = (0..20)
            .map(|x| buf.get(x, 0).symbol().chars().next().unwrap_or(' '))
            .collect();
        assert!(content.contains("Test"));
    }

    #[test]
    fn test_spinner_widget_empty_area() {
        let spinner = Spinner::dots();
        let widget = SpinnerWidget::new(&spinner);

        let mut buf = create_test_buffer(0, 0);
        let area = Rect::new(0, 0, 0, 0);
        // Should not panic
        widget.render(area, &mut buf);
    }

    #[test]
    fn test_status_spinner_new() {
        let spinner = Spinner::dots();
        let widget = StatusSpinner::new(&spinner, "Loading...");
        assert_eq!(widget.status, "Loading...");
        assert!(widget.detail.is_none());
        assert!(widget.start_time.is_none());
    }

    #[test]
    fn test_status_spinner_with_detail() {
        let spinner = Spinner::dots();
        let widget = StatusSpinner::new(&spinner, "Loading...").detail("Please wait");
        assert_eq!(widget.detail, Some("Please wait"));
    }

    #[test]
    fn test_status_spinner_with_timer() {
        let spinner = Spinner::dots();
        let start = Instant::now();
        let widget = StatusSpinner::new(&spinner, "Loading...").with_timer(start);
        assert!(widget.start_time.is_some());
    }

    #[test]
    fn test_status_spinner_render() {
        let spinner = Spinner::dots();
        let widget = StatusSpinner::new(&spinner, "Loading...").detail("Detail text");

        let mut buf = create_test_buffer(40, 2);
        let area = Rect::new(0, 0, 40, 2);
        widget.render(area, &mut buf);

        // Check first line contains status
        let line1: String = (0..40)
            .map(|x| buf.get(x, 0).symbol().chars().next().unwrap_or(' '))
            .collect();
        assert!(line1.contains("Loading"));

        // Check second line contains detail
        let line2: String = (0..40)
            .map(|x| buf.get(x, 1).symbol().chars().next().unwrap_or(' '))
            .collect();
        assert!(line2.contains("Detail"));
    }

    #[test]
    fn test_progress_spinner_new() {
        let spinner = Spinner::dots();
        let widget = ProgressSpinner::new(&spinner, "Processing...", 42, 100);
        assert_eq!(widget.label, "Processing...");
        assert_eq!(widget.current, 42);
        assert_eq!(widget.total, 100);
    }

    #[test]
    fn test_progress_spinner_render() {
        let spinner = Spinner::dots();
        let widget = ProgressSpinner::new(&spinner, "Files", 42, 100);

        let mut buf = create_test_buffer(30, 1);
        let area = Rect::new(0, 0, 30, 1);
        widget.render(area, &mut buf);

        // Check that progress is rendered
        let content: String = (0..30)
            .map(|x| buf.get(x, 0).symbol().chars().next().unwrap_or(' '))
            .collect();
        assert!(content.contains("Files"));
        assert!(content.contains("42"));
        assert!(content.contains("100"));
    }

    #[test]
    fn test_thinking_indicator_new() {
        let spinner = Spinner::dots();
        let widget = ThinkingIndicator::new(&spinner);
        assert!(widget.pulse.is_none());
    }

    #[test]
    fn test_thinking_indicator_with_pulse() {
        let spinner = Spinner::dots();
        let pulse = Pulse::new(1000);
        let widget = ThinkingIndicator::new(&spinner).with_pulse(&pulse);
        assert!(widget.pulse.is_some());
    }

    #[test]
    fn test_thinking_indicator_render() {
        let spinner = Spinner::dots();
        let widget = ThinkingIndicator::new(&spinner);

        let mut buf = create_test_buffer(10, 1);
        let area = Rect::new(0, 0, 10, 1);
        widget.render(area, &mut buf);

        // Check that spinner char was rendered
        let first_char = buf.get(0, 0).symbol();
        assert!(!first_char.is_empty());
    }

    #[test]
    fn test_thinking_indicator_with_pulse_render() {
        let spinner = Spinner::dots();
        let pulse = Pulse::new(1000);
        let widget = ThinkingIndicator::new(&spinner).with_pulse(&pulse);

        let mut buf = create_test_buffer(20, 1);
        let area = Rect::new(0, 0, 20, 1);
        widget.render(area, &mut buf);

        // Should render without panic and include "Thinking"
        let content: String = (0..20)
            .map(|x| buf.get(x, 0).symbol().chars().next().unwrap_or(' '))
            .collect();
        assert!(content.contains("Thinking"));
    }

    #[test]
    fn test_thinking_indicator_with_label() {
        let spinner = Spinner::dots();
        let widget = ThinkingIndicator::new(&spinner).label("Processing...");
        assert_eq!(widget.label, Some("Processing..."));
    }

    #[test]
    fn test_tool_indicator_new() {
        let indicator = ToolIndicator::new("file_search");
        assert_eq!(indicator.tool_name(), "file_search");
    }

    #[test]
    fn test_tool_indicator_tick() {
        let mut indicator = ToolIndicator::new("bash");
        indicator.tick();
        // Should not panic
    }

    #[test]
    fn test_tool_indicator_render() {
        let indicator = ToolIndicator::new("read_file");

        let mut buf = create_test_buffer(50, 1);
        let area = Rect::new(0, 0, 50, 1);
        (&indicator).render(area, &mut buf);

        // Check that content includes "Running" and tool name
        let content: String = (0..50)
            .map(|x| buf.get(x, 0).symbol().chars().next().unwrap_or(' '))
            .collect();
        assert!(content.contains("Running"));
        assert!(content.contains("read_file"));
    }

    #[test]
    fn test_streaming_indicator_new() {
        let indicator = StreamingIndicator::new();
        assert_eq!(indicator.token_count(), 0);
    }

    #[test]
    fn test_streaming_indicator_add_tokens() {
        let mut indicator = StreamingIndicator::new();
        indicator.add_tokens(100);
        assert_eq!(indicator.token_count(), 100);
        indicator.add_tokens(50);
        assert_eq!(indicator.token_count(), 150);
    }

    #[test]
    fn test_streaming_indicator_render() {
        let mut indicator = StreamingIndicator::new();
        indicator.add_tokens(1500);

        let mut buf = create_test_buffer(50, 1);
        let area = Rect::new(0, 0, 50, 1);
        (&indicator).render(area, &mut buf);

        // Check that content includes "Streaming"
        let content: String = (0..50)
            .map(|x| buf.get(x, 0).symbol().chars().next().unwrap_or(' '))
            .collect();
        assert!(content.contains("Streaming"));
    }

    #[test]
    fn test_approval_indicator_new() {
        let indicator = ApprovalIndicator::new();
        assert_eq!(indicator.message(), "Awaiting approval...");
    }

    #[test]
    fn test_approval_indicator_with_message() {
        let indicator = ApprovalIndicator::with_message("Please confirm");
        assert_eq!(indicator.message(), "Please confirm");
    }

    #[test]
    fn test_approval_indicator_set_message() {
        let mut indicator = ApprovalIndicator::new();
        indicator.set_message("New message");
        assert_eq!(indicator.message(), "New message");
    }

    #[test]
    fn test_approval_indicator_render() {
        let indicator = ApprovalIndicator::new();

        let mut buf = create_test_buffer(50, 1);
        let area = Rect::new(0, 0, 50, 1);
        (&indicator).render(area, &mut buf);

        // Check that content includes the message
        let content: String = (0..50)
            .map(|x| buf.get(x, 0).symbol().chars().next().unwrap_or(' '))
            .collect();
        assert!(content.contains("Awaiting"));
    }
}
