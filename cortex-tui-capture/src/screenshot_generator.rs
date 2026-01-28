//! TUI Screenshot Generator for comprehensive debugging.
//!
//! This module provides a command-line tool to generate screenshots of ALL
//! possible TUI states with mocked data. This is invaluable for:
//! - Visual regression testing
//! - Debugging UI rendering
//! - Documenting TUI behavior
//! - AI agent visual understanding
//!
//! ## Usage
//!
//! ```bash
//! # Generate all screenshots
//! cargo run --bin generate_tui_screenshots
//!
//! # Or with custom output directory
//! cargo run --bin generate_tui_screenshots -- --output ./my-screenshots
//! ```
//!
//! ## Generated Screenshots
//!
//! The generator creates screenshots for:
//! - All views (Session, Approval, Questions, Settings, Help)
//! - All widget states (autocomplete, modals, dropdowns)
//! - All interaction states (streaming, tool execution, errors)
//! - All permission modes
//! - Edge cases and error conditions

use crate::config::CaptureConfig;
use crate::mock_terminal::MockTerminal;
use crate::types::CaptureResult;
use std::collections::HashMap;
use std::path::PathBuf;
use tokio::fs;

/// Default output directory for screenshots.
pub const DEFAULT_OUTPUT_DIR: &str = "./tui-screenshots";

/// A single screenshot scenario to generate.
#[derive(Debug, Clone)]
pub struct ScreenshotScenario {
    /// Unique identifier for this scenario.
    pub id: String,
    /// Human-readable name.
    pub name: String,
    /// Category for grouping.
    pub category: String,
    /// Description of what this shows.
    pub description: String,
    /// Tags for filtering.
    pub tags: Vec<String>,
}

impl ScreenshotScenario {
    /// Create a new scenario.
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        category: impl Into<String>,
        description: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            category: category.into(),
            description: description.into(),
            tags: Vec::new(),
        }
    }

    /// Add tags to the scenario.
    pub fn with_tags(mut self, tags: Vec<&str>) -> Self {
        self.tags = tags.into_iter().map(String::from).collect();
        self
    }

    /// Get the filename for this scenario.
    pub fn filename(&self) -> String {
        format!(
            "{}_{}.md",
            self.category.replace(' ', "_").to_lowercase(),
            self.id.replace(' ', "_").to_lowercase()
        )
    }
}

/// Configuration for the screenshot generator.
#[derive(Debug, Clone)]
pub struct GeneratorConfig {
    /// Output directory for screenshots.
    pub output_dir: PathBuf,
    /// Terminal width.
    pub width: u16,
    /// Terminal height.
    pub height: u16,
    /// Whether to generate an index file.
    pub generate_index: bool,
    /// Whether to include ASCII art in output.
    pub include_ascii: bool,
    /// Categories to include (empty = all).
    pub categories: Vec<String>,
    /// Tags to filter by (empty = all).
    pub tags: Vec<String>,
}

impl Default for GeneratorConfig {
    fn default() -> Self {
        Self {
            output_dir: PathBuf::from(DEFAULT_OUTPUT_DIR),
            width: 120,
            height: 40,
            generate_index: true,
            include_ascii: true,
            categories: Vec::new(),
            tags: Vec::new(),
        }
    }
}

impl GeneratorConfig {
    /// Create with a specific output directory.
    pub fn with_output_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.output_dir = dir.into();
        self
    }

    /// Set terminal dimensions.
    pub fn with_size(mut self, width: u16, height: u16) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    /// Filter by categories.
    pub fn with_categories(mut self, categories: Vec<&str>) -> Self {
        self.categories = categories.into_iter().map(String::from).collect();
        self
    }
}

/// Result of generating screenshots.
#[derive(Debug)]
pub struct GeneratorResult {
    /// Total scenarios attempted.
    pub total: usize,
    /// Successfully generated.
    pub success: usize,
    /// Failed scenarios.
    pub failed: Vec<(String, String)>,
    /// Output directory.
    pub output_dir: PathBuf,
    /// Generated files.
    pub files: Vec<PathBuf>,
}

impl GeneratorResult {
    /// Check if all scenarios succeeded.
    pub fn all_success(&self) -> bool {
        self.failed.is_empty()
    }

    /// Get summary string.
    pub fn summary(&self) -> String {
        format!(
            "Generated {} of {} screenshots ({} failed) in {:?}",
            self.success,
            self.total,
            self.failed.len(),
            self.output_dir
        )
    }
}

/// The main screenshot generator.
pub struct ScreenshotGenerator {
    config: GeneratorConfig,
    scenarios: Vec<ScreenshotScenario>,
    capture_config: CaptureConfig,
}

impl ScreenshotGenerator {
    /// Create a new generator with default configuration.
    pub fn new() -> Self {
        Self::with_config(GeneratorConfig::default())
    }

    /// Create with specific configuration.
    pub fn with_config(config: GeneratorConfig) -> Self {
        let capture_config = CaptureConfig::new(config.width, config.height)
            .with_title("TUI Screenshots")
            .with_timestamps(true)
            .with_frame_numbers(true);

        let mut generator = Self {
            config,
            scenarios: Vec::new(),
            capture_config,
        };

        // Register all built-in scenarios
        generator.register_all_scenarios();
        generator
    }

    /// Register all built-in scenarios.
    fn register_all_scenarios(&mut self) {
        // === VIEW SCENARIOS ===
        self.register_view_scenarios();

        // === AUTOCOMPLETE SCENARIOS ===
        self.register_autocomplete_scenarios();

        // === MODAL SCENARIOS ===
        self.register_modal_scenarios();

        // === STREAMING SCENARIOS ===
        self.register_streaming_scenarios();

        // === TOOL SCENARIOS ===
        self.register_tool_scenarios();

        // === APPROVAL SCENARIOS ===
        self.register_approval_scenarios();

        // === PERMISSION SCENARIOS ===
        self.register_permission_scenarios();

        // === MESSAGE SCENARIOS ===
        self.register_message_scenarios();

        // === ERROR SCENARIOS ===
        self.register_error_scenarios();

        // === SIDEBAR SCENARIOS ===
        self.register_sidebar_scenarios();

        // === QUESTION SCENARIOS ===
        self.register_question_scenarios();

        // === INPUT SCENARIOS ===
        self.register_input_scenarios();

        // === SCROLL SCENARIOS ===
        self.register_scroll_scenarios();

        // === ANIMATION SCENARIOS ===
        self.register_animation_scenarios();
    }

    fn register_view_scenarios(&mut self) {
        self.scenarios.extend(vec![
            ScreenshotScenario::new(
                "empty_session",
                "Empty Session View",
                "views",
                "Initial empty session with no messages",
            )
            .with_tags(vec!["session", "empty", "initial"]),
            ScreenshotScenario::new(
                "session_with_messages",
                "Session with Messages",
                "views",
                "Session view with user and assistant messages",
            )
            .with_tags(vec!["session", "messages", "conversation"]),
            ScreenshotScenario::new(
                "help_view",
                "Help View",
                "views",
                "The help overlay showing keybindings",
            )
            .with_tags(vec!["help", "keybindings"]),
            ScreenshotScenario::new(
                "settings_view",
                "Settings View",
                "views",
                "Settings panel with configuration options",
            )
            .with_tags(vec!["settings", "config"]),
        ]);
    }

    fn register_autocomplete_scenarios(&mut self) {
        self.scenarios.extend(vec![
            ScreenshotScenario::new(
                "autocomplete_commands",
                "Command Autocomplete",
                "autocomplete",
                "Autocomplete popup showing slash commands",
            )
            .with_tags(vec!["autocomplete", "commands", "slash"]),
            ScreenshotScenario::new(
                "autocomplete_commands_filtered",
                "Filtered Command Autocomplete",
                "autocomplete",
                "Autocomplete with filter query showing matching commands",
            )
            .with_tags(vec!["autocomplete", "commands", "filter"]),
            ScreenshotScenario::new(
                "autocomplete_mentions",
                "Mention Autocomplete",
                "autocomplete",
                "Autocomplete popup showing @ mentions",
            )
            .with_tags(vec!["autocomplete", "mentions", "at"]),
            ScreenshotScenario::new(
                "autocomplete_scroll",
                "Scrollable Autocomplete",
                "autocomplete",
                "Autocomplete with many items showing scrollbar",
            )
            .with_tags(vec!["autocomplete", "scroll", "long"]),
            ScreenshotScenario::new(
                "autocomplete_selected",
                "Autocomplete with Selection",
                "autocomplete",
                "Autocomplete with an item selected (highlighted)",
            )
            .with_tags(vec!["autocomplete", "selection", "highlight"]),
        ]);
    }

    fn register_modal_scenarios(&mut self) {
        self.scenarios.extend(vec![
            ScreenshotScenario::new(
                "modal_model_picker",
                "Model Picker Modal",
                "modals",
                "Modal for selecting AI model",
            )
            .with_tags(vec!["modal", "model", "picker"]),
            ScreenshotScenario::new(
                "modal_command_palette",
                "Command Palette",
                "modals",
                "Command palette modal with search",
            )
            .with_tags(vec!["modal", "command", "palette"]),
            ScreenshotScenario::new(
                "modal_export",
                "Export Modal",
                "modals",
                "Session export dialog",
            )
            .with_tags(vec!["modal", "export"]),
            ScreenshotScenario::new(
                "modal_form",
                "Form Modal",
                "modals",
                "Generic form modal with inputs",
            )
            .with_tags(vec!["modal", "form", "input"]),
        ]);
    }

    fn register_streaming_scenarios(&mut self) {
        self.scenarios.extend(vec![
            ScreenshotScenario::new(
                "streaming_started",
                "Streaming Started",
                "streaming",
                "Initial streaming state with thinking indicator",
            )
            .with_tags(vec!["streaming", "thinking", "start"]),
            ScreenshotScenario::new(
                "streaming_in_progress",
                "Streaming In Progress",
                "streaming",
                "Active streaming with partial response",
            )
            .with_tags(vec!["streaming", "progress", "partial"]),
            ScreenshotScenario::new(
                "streaming_with_spinner",
                "Streaming with Spinner",
                "streaming",
                "Streaming state showing animated spinner",
            )
            .with_tags(vec!["streaming", "spinner", "animation"]),
            ScreenshotScenario::new(
                "streaming_completed",
                "Streaming Completed",
                "streaming",
                "State after streaming completes",
            )
            .with_tags(vec!["streaming", "complete", "done"]),
        ]);
    }

    fn register_tool_scenarios(&mut self) {
        self.scenarios.extend(vec![
            ScreenshotScenario::new(
                "tool_pending",
                "Tool Pending Execution",
                "tools",
                "Tool call waiting to execute",
            )
            .with_tags(vec!["tool", "pending", "waiting"]),
            ScreenshotScenario::new(
                "tool_running",
                "Tool Running",
                "tools",
                "Tool actively executing with spinner",
            )
            .with_tags(vec!["tool", "running", "executing"]),
            ScreenshotScenario::new(
                "tool_completed",
                "Tool Completed",
                "tools",
                "Tool finished successfully with output",
            )
            .with_tags(vec!["tool", "completed", "success"]),
            ScreenshotScenario::new(
                "tool_failed",
                "Tool Failed",
                "tools",
                "Tool execution that failed with error",
            )
            .with_tags(vec!["tool", "failed", "error"]),
            ScreenshotScenario::new(
                "tool_collapsed",
                "Tool Collapsed",
                "tools",
                "Tool display in collapsed state",
            )
            .with_tags(vec!["tool", "collapsed", "minimized"]),
            ScreenshotScenario::new(
                "tool_expanded",
                "Tool Expanded",
                "tools",
                "Tool display fully expanded with details",
            )
            .with_tags(vec!["tool", "expanded", "details"]),
            ScreenshotScenario::new(
                "tool_multiple",
                "Multiple Tools",
                "tools",
                "Multiple tool calls displayed together",
            )
            .with_tags(vec!["tool", "multiple", "list"]),
        ]);
    }

    fn register_approval_scenarios(&mut self) {
        self.scenarios.extend(vec![
            ScreenshotScenario::new(
                "approval_simple",
                "Simple Approval",
                "approval",
                "Basic tool approval dialog",
            )
            .with_tags(vec!["approval", "simple", "dialog"]),
            ScreenshotScenario::new(
                "approval_with_diff",
                "Approval with Diff",
                "approval",
                "Tool approval showing file diff",
            )
            .with_tags(vec!["approval", "diff", "file"]),
            ScreenshotScenario::new(
                "approval_dangerous",
                "Dangerous Operation Approval",
                "approval",
                "Approval for potentially dangerous operation",
            )
            .with_tags(vec!["approval", "dangerous", "warning"]),
            ScreenshotScenario::new(
                "approval_modes",
                "Approval Mode Selection",
                "approval",
                "Approval showing mode options (ask/session/always)",
            )
            .with_tags(vec!["approval", "modes", "options"]),
        ]);
    }

    fn register_permission_scenarios(&mut self) {
        self.scenarios.extend(vec![
            ScreenshotScenario::new(
                "permission_high",
                "High Security Mode",
                "permissions",
                "UI in high security (ask) permission mode",
            )
            .with_tags(vec!["permission", "high", "ask"]),
            ScreenshotScenario::new(
                "permission_medium",
                "Medium Security Mode",
                "permissions",
                "UI in medium permission mode",
            )
            .with_tags(vec!["permission", "medium"]),
            ScreenshotScenario::new(
                "permission_low",
                "Low Security Mode",
                "permissions",
                "UI in low (auto) permission mode",
            )
            .with_tags(vec!["permission", "low", "auto"]),
            ScreenshotScenario::new(
                "permission_yolo",
                "YOLO Mode",
                "permissions",
                "UI in YOLO (all auto-approved) mode",
            )
            .with_tags(vec!["permission", "yolo"]),
        ]);
    }

    fn register_message_scenarios(&mut self) {
        self.scenarios.extend(vec![
            ScreenshotScenario::new(
                "message_user",
                "User Message",
                "messages",
                "A single user message",
            )
            .with_tags(vec!["message", "user"]),
            ScreenshotScenario::new(
                "message_assistant",
                "Assistant Message",
                "messages",
                "A single assistant message",
            )
            .with_tags(vec!["message", "assistant"]),
            ScreenshotScenario::new(
                "message_long",
                "Long Message",
                "messages",
                "A very long message with wrapping",
            )
            .with_tags(vec!["message", "long", "wrap"]),
            ScreenshotScenario::new(
                "message_code_block",
                "Message with Code Block",
                "messages",
                "Message containing syntax-highlighted code",
            )
            .with_tags(vec!["message", "code", "syntax"]),
            ScreenshotScenario::new(
                "message_markdown",
                "Markdown Message",
                "messages",
                "Message with various markdown formatting",
            )
            .with_tags(vec!["message", "markdown", "format"]),
        ]);
    }

    fn register_error_scenarios(&mut self) {
        self.scenarios.extend(vec![
            ScreenshotScenario::new(
                "error_toast",
                "Error Toast",
                "errors",
                "Error notification toast",
            )
            .with_tags(vec!["error", "toast", "notification"]),
            ScreenshotScenario::new(
                "error_streaming",
                "Streaming Error",
                "errors",
                "Error during streaming response",
            )
            .with_tags(vec!["error", "streaming"]),
            ScreenshotScenario::new(
                "error_connection",
                "Connection Error",
                "errors",
                "Network/connection error display",
            )
            .with_tags(vec!["error", "connection", "network"]),
            ScreenshotScenario::new(
                "warning_toast",
                "Warning Toast",
                "errors",
                "Warning notification toast",
            )
            .with_tags(vec!["warning", "toast", "notification"]),
            ScreenshotScenario::new(
                "info_toast",
                "Info Toast",
                "errors",
                "Informational notification toast",
            )
            .with_tags(vec!["info", "toast", "notification"]),
        ]);
    }

    fn register_sidebar_scenarios(&mut self) {
        self.scenarios.extend(vec![
            ScreenshotScenario::new(
                "sidebar_visible",
                "Sidebar Visible",
                "sidebar",
                "Session with sidebar open",
            )
            .with_tags(vec!["sidebar", "visible", "open"]),
            ScreenshotScenario::new(
                "sidebar_hidden",
                "Sidebar Hidden",
                "sidebar",
                "Session with sidebar collapsed",
            )
            .with_tags(vec!["sidebar", "hidden", "closed"]),
            ScreenshotScenario::new(
                "sidebar_sessions",
                "Sidebar with Sessions",
                "sidebar",
                "Sidebar showing session list",
            )
            .with_tags(vec!["sidebar", "sessions", "list"]),
            ScreenshotScenario::new(
                "sidebar_selected",
                "Sidebar Selection",
                "sidebar",
                "Sidebar with selected session",
            )
            .with_tags(vec!["sidebar", "selected", "focus"]),
        ]);
    }

    fn register_question_scenarios(&mut self) {
        self.scenarios.extend(vec![
            ScreenshotScenario::new(
                "question_single",
                "Single Choice Question",
                "questions",
                "Question prompt with single selection",
            )
            .with_tags(vec!["question", "single", "choice"]),
            ScreenshotScenario::new(
                "question_multiple",
                "Multiple Choice Question",
                "questions",
                "Question prompt with multiple selections",
            )
            .with_tags(vec!["question", "multiple", "choice"]),
            ScreenshotScenario::new(
                "question_text",
                "Text Input Question",
                "questions",
                "Question prompt expecting text input",
            )
            .with_tags(vec!["question", "text", "input"]),
            ScreenshotScenario::new(
                "question_tabs",
                "Question with Tabs",
                "questions",
                "Multi-step question with tab navigation",
            )
            .with_tags(vec!["question", "tabs", "multi"]),
        ]);
    }

    fn register_input_scenarios(&mut self) {
        self.scenarios.extend(vec![
            ScreenshotScenario::new(
                "input_empty",
                "Empty Input",
                "input",
                "Input field when empty",
            )
            .with_tags(vec!["input", "empty"]),
            ScreenshotScenario::new(
                "input_with_text",
                "Input with Text",
                "input",
                "Input field with user typing",
            )
            .with_tags(vec!["input", "text", "typing"]),
            ScreenshotScenario::new(
                "input_multiline",
                "Multiline Input",
                "input",
                "Input field with multiple lines",
            )
            .with_tags(vec!["input", "multiline"]),
            ScreenshotScenario::new(
                "input_with_cursor",
                "Input with Cursor",
                "input",
                "Input showing cursor position",
            )
            .with_tags(vec!["input", "cursor"]),
            ScreenshotScenario::new(
                "input_command",
                "Command Input",
                "input",
                "Input with slash command being typed",
            )
            .with_tags(vec!["input", "command", "slash"]),
        ]);
    }

    fn register_scroll_scenarios(&mut self) {
        self.scenarios.extend(vec![
            ScreenshotScenario::new(
                "scroll_top",
                "Scrolled to Top",
                "scroll",
                "Chat scrolled to oldest messages",
            )
            .with_tags(vec!["scroll", "top"]),
            ScreenshotScenario::new(
                "scroll_bottom",
                "Scrolled to Bottom",
                "scroll",
                "Chat at bottom (newest messages)",
            )
            .with_tags(vec!["scroll", "bottom"]),
            ScreenshotScenario::new(
                "scroll_middle",
                "Scrolled Middle",
                "scroll",
                "Chat scrolled to middle",
            )
            .with_tags(vec!["scroll", "middle"]),
            ScreenshotScenario::new(
                "scrollbar_visible",
                "Visible Scrollbar",
                "scroll",
                "Scrollbar indicator visible",
            )
            .with_tags(vec!["scroll", "scrollbar", "visible"]),
        ]);
    }

    fn register_animation_scenarios(&mut self) {
        self.scenarios.extend(vec![
            ScreenshotScenario::new(
                "spinner_frame_1",
                "Spinner Frame 1",
                "animations",
                "Spinner animation frame 1",
            )
            .with_tags(vec!["animation", "spinner", "frame"]),
            ScreenshotScenario::new(
                "spinner_frame_2",
                "Spinner Frame 2",
                "animations",
                "Spinner animation frame 2",
            )
            .with_tags(vec!["animation", "spinner", "frame"]),
            ScreenshotScenario::new(
                "spinner_frame_3",
                "Spinner Frame 3",
                "animations",
                "Spinner animation frame 3",
            )
            .with_tags(vec!["animation", "spinner", "frame"]),
            ScreenshotScenario::new(
                "brain_pulse",
                "Brain Pulse Animation",
                "animations",
                "Thinking indicator brain pulse",
            )
            .with_tags(vec!["animation", "brain", "pulse"]),
            ScreenshotScenario::new(
                "typewriter_effect",
                "Typewriter Effect",
                "animations",
                "Text appearing with typewriter effect",
            )
            .with_tags(vec!["animation", "typewriter", "text"]),
        ]);
    }

    /// Get all registered scenarios.
    pub fn scenarios(&self) -> &[ScreenshotScenario] {
        &self.scenarios
    }

    /// Get scenarios filtered by category.
    pub fn scenarios_by_category(&self, category: &str) -> Vec<&ScreenshotScenario> {
        self.scenarios
            .iter()
            .filter(|s| s.category.eq_ignore_ascii_case(category))
            .collect()
    }

    /// Get all category names.
    pub fn categories(&self) -> Vec<String> {
        let mut cats: Vec<_> = self.scenarios.iter().map(|s| s.category.clone()).collect();
        cats.sort();
        cats.dedup();
        cats
    }

    /// Generate all screenshots.
    pub async fn generate_all(&self) -> CaptureResult<GeneratorResult> {
        let mut result = GeneratorResult {
            total: self.scenarios.len(),
            success: 0,
            failed: Vec::new(),
            output_dir: self.config.output_dir.clone(),
            files: Vec::new(),
        };

        // Create output directory
        fs::create_dir_all(&self.config.output_dir).await?;

        // Create category subdirectories
        for category in self.categories() {
            let cat_dir = self.config.output_dir.join(&category);
            fs::create_dir_all(&cat_dir).await?;
        }

        // Generate each scenario
        for scenario in &self.scenarios {
            // Check filters
            if !self.config.categories.is_empty()
                && !self
                    .config
                    .categories
                    .iter()
                    .any(|c| c.eq_ignore_ascii_case(&scenario.category))
            {
                continue;
            }

            match self.generate_scenario(scenario).await {
                Ok(file_path) => {
                    result.success += 1;
                    result.files.push(file_path);
                }
                Err(e) => {
                    result
                        .failed
                        .push((scenario.id.clone(), format!("{:?}", e)));
                }
            }
        }

        // Generate index if configured
        if self.config.generate_index {
            self.generate_index(&result).await?;
        }

        Ok(result)
    }

    /// Generate a single scenario.
    async fn generate_scenario(&self, scenario: &ScreenshotScenario) -> CaptureResult<PathBuf> {
        let mut terminal = MockTerminal::from_config(self.capture_config.clone())?;

        // Generate the frame content based on scenario
        let content = self.create_scenario_content(scenario);

        // Draw and capture
        terminal.draw(|frame| {
            use ratatui::prelude::*;
            use ratatui::widgets::*;

            // Create the mock UI for this scenario
            let area = frame.area();

            // Draw border with scenario info
            let block = Block::default()
                .title(format!(" {} ", scenario.name))
                .title_style(Style::default().fg(Color::Cyan).bold())
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::DarkGray));

            let inner = block.inner(area);
            frame.render_widget(block, area);

            // Render the scenario content
            let paragraph = Paragraph::new(content.clone())
                .wrap(Wrap { trim: false })
                .style(Style::default());

            frame.render_widget(paragraph, inner);
        })?;

        terminal.capture_frame(Some(&scenario.name));

        // Generate markdown content
        let markdown = self.scenario_to_markdown(scenario, &terminal);

        // Write to file
        let file_path = self
            .config
            .output_dir
            .join(&scenario.category)
            .join(scenario.filename());
        fs::write(&file_path, markdown).await?;

        Ok(file_path)
    }

    /// Create mock content for a scenario.
    fn create_scenario_content(&self, scenario: &ScreenshotScenario) -> String {
        match scenario.id.as_str() {
            // === VIEW SCENARIOS ===
            "empty_session" => self.mock_empty_session(),
            "session_with_messages" => self.mock_session_with_messages(),
            "help_view" => self.mock_help_view(),
            "settings_view" => self.mock_settings_view(),

            // === AUTOCOMPLETE ===
            "autocomplete_commands" => self.mock_autocomplete_commands(),
            "autocomplete_commands_filtered" => self.mock_autocomplete_filtered(),
            "autocomplete_mentions" => self.mock_autocomplete_mentions(),
            "autocomplete_scroll" => self.mock_autocomplete_scroll(),
            "autocomplete_selected" => self.mock_autocomplete_selected(),

            // === MODALS ===
            "modal_model_picker" => self.mock_model_picker(),
            "modal_command_palette" => self.mock_command_palette(),
            "modal_export" => self.mock_export_modal(),
            "modal_form" => self.mock_form_modal(),

            // === STREAMING ===
            "streaming_started" => self.mock_streaming_started(),
            "streaming_in_progress" => self.mock_streaming_progress(),
            "streaming_with_spinner" => self.mock_streaming_spinner(),
            "streaming_completed" => self.mock_streaming_completed(),

            // === TOOLS ===
            "tool_pending" => self.mock_tool_pending(),
            "tool_running" => self.mock_tool_running(),
            "tool_completed" => self.mock_tool_completed(),
            "tool_failed" => self.mock_tool_failed(),
            "tool_collapsed" => self.mock_tool_collapsed(),
            "tool_expanded" => self.mock_tool_expanded(),
            "tool_multiple" => self.mock_tool_multiple(),

            // === APPROVAL ===
            "approval_simple" => self.mock_approval_simple(),
            "approval_with_diff" => self.mock_approval_diff(),
            "approval_dangerous" => self.mock_approval_dangerous(),
            "approval_modes" => self.mock_approval_modes(),

            // === PERMISSIONS ===
            "permission_high" => self.mock_permission_high(),
            "permission_medium" => self.mock_permission_medium(),
            "permission_low" => self.mock_permission_low(),
            "permission_yolo" => self.mock_permission_yolo(),

            // === MESSAGES ===
            "message_user" => self.mock_message_user(),
            "message_assistant" => self.mock_message_assistant(),
            "message_long" => self.mock_message_long(),
            "message_code_block" => self.mock_message_code(),
            "message_markdown" => self.mock_message_markdown(),

            // === ERRORS ===
            "error_toast" => self.mock_error_toast(),
            "error_streaming" => self.mock_error_streaming(),
            "error_connection" => self.mock_error_connection(),
            "warning_toast" => self.mock_warning_toast(),
            "info_toast" => self.mock_info_toast(),

            // === SIDEBAR ===
            "sidebar_visible" => self.mock_sidebar_visible(),
            "sidebar_hidden" => self.mock_sidebar_hidden(),
            "sidebar_sessions" => self.mock_sidebar_sessions(),
            "sidebar_selected" => self.mock_sidebar_selected(),

            // === QUESTIONS ===
            "question_single" => self.mock_question_single(),
            "question_multiple" => self.mock_question_multiple(),
            "question_text" => self.mock_question_text(),
            "question_tabs" => self.mock_question_tabs(),

            // === INPUT ===
            "input_empty" => self.mock_input_empty(),
            "input_with_text" => self.mock_input_text(),
            "input_multiline" => self.mock_input_multiline(),
            "input_with_cursor" => self.mock_input_cursor(),
            "input_command" => self.mock_input_command(),

            // === SCROLL ===
            "scroll_top" => self.mock_scroll_top(),
            "scroll_bottom" => self.mock_scroll_bottom(),
            "scroll_middle" => self.mock_scroll_middle(),
            "scrollbar_visible" => self.mock_scrollbar_visible(),

            // === ANIMATIONS ===
            "spinner_frame_1" => self.mock_spinner_frame(1),
            "spinner_frame_2" => self.mock_spinner_frame(2),
            "spinner_frame_3" => self.mock_spinner_frame(3),
            "brain_pulse" => self.mock_brain_pulse(),
            "typewriter_effect" => self.mock_typewriter(),

            // Default
            _ => format!(
                "Mock content for: {}\n\n{}",
                scenario.name, scenario.description
            ),
        }
    }

    // ========================================================================
    // MOCK CONTENT GENERATORS
    // ========================================================================

    fn mock_empty_session(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│                                                                             │
│                                                                             │
│          %%#*##*****###@@            Welcome to Cortex                      │
│      @%***+****+++#+**#%#@@@@        ─────────────────                      │
│    @%*++*%#*+*+*#+++##*%%++@@@@                                             │
│ @%***+**+++***+*#++*****%%@@%*%@@    Model: claude-sonnet-4-20250514        │
│ %++****+##++*++*##******%@*#@%#@@@                                          │
│@#*#*++++@#****+++++*##++##%%%*#@@@@  Type a message below to start.         │
│%*++*+++***+*#*+++**++++**%@%#*%@@@@  Press Ctrl+K for command palette.      │
│@**+**+**+#*#+++#*+###*#####@@@@@@@@  Press ? for help.                      │
│ ##@@%@@#+#**###%@@%%%%#####%@@@@@@@                                         │
│   @@@@ @@@@@#%@@@@@@%*+**#*#@@@@                                            │
│           @@@@   @@%%@%%%%%%@@@                                             │
│                     @##@@@@@@                                               │
│                                                                             │
├─────────────────────────────────────────────────────────────────────────────┤
│ > _                                                                         │
├─────────────────────────────────────────────────────────────────────────────┤
│ Enter submit · Ctrl+K palette · Ctrl+M model · ? help           [ASK MODE] │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_session_with_messages(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│ Session: Project Analysis                                        v0.1.0    │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│ > How do I add a new command to the TUI?                                    │
│                                                                             │
│ To add a new command to the TUI, you need to:                               │
│                                                                             │
│ 1. Register the command in `registry.rs`:                                   │
│    ```rust                                                                  │
│    registry.register(CommandDef::new(                                       │
│        "your-command",                                                      │
│        &["alias"],                                                          │
│        "Description",                                                       │
│        "/your-command [args]",                                              │
│        CommandCategory::General,                                            │
│        true,                                                                │
│    ));                                                                      │
│    ```                                                                      │
│                                                                             │
│ 2. Add the handler in `executor.rs`                                         │
│                                                                             │
│ > Thanks! Can you show me an example?                                       │
│                                                                             │
├─────────────────────────────────────────────────────────────────────────────┤
│ > _                                                                         │
├─────────────────────────────────────────────────────────────────────────────┤
│ Enter submit · Ctrl+K palette · Ctrl+M model · ? help           [ASK MODE] │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_help_view(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│ Help - Keyboard Shortcuts                                                   │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│ ══════════════════════════════════════════════════════════════════════════  │
│                            GLOBAL                                           │
│ ══════════════════════════════════════════════════════════════════════════  │
│  Ctrl+Q       Quit application                                              │
│  Ctrl+K       Open command palette                                          │
│  Ctrl+M       Switch model                                                  │
│  Ctrl+N       New session                                                   │
│  Ctrl+B       Toggle sidebar                                                │
│  ?            Show this help                                                │
│  Tab          Cycle permission mode                                         │
│                                                                             │
│ ══════════════════════════════════════════════════════════════════════════  │
│                            CHAT                                             │
│ ══════════════════════════════════════════════════════════════════════════  │
│  j/k          Scroll up/down                                                │
│  g/G          Jump to top/bottom                                            │
│  y            Copy selection                                                │
│  e            Toggle tool details                                           │
│                                                                             │
│                              [Press ? or Esc to close]                      │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_settings_view(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│ Settings                                                                    │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│ ┌─ Display ─────────────────────────────────────────────────────────────┐   │
│ │  [x] Show timestamps on messages                                      │   │
│ │  [x] Show line numbers in code blocks                                 │   │
│ │  [ ] Compact mode                                                     │   │
│ │  [x] Syntax highlighting                                              │   │
│ └───────────────────────────────────────────────────────────────────────┘   │
│                                                                             │
│ ┌─ Model ───────────────────────────────────────────────────────────────┐   │
│ │  Provider:     cortex                                                 │   │
│ │  Model:        gpt-4                                                  │   │
│ │  Temperature:  0.7                                                    │   │
│ │  Max Tokens:   4096                                                   │   │
│ └───────────────────────────────────────────────────────────────────────┘   │
│                                                                             │
│ ┌─ Security ────────────────────────────────────────────────────────────┐   │
│ │  Permission Mode:  [ASK] Ask for each tool                            │   │
│ │  Sandbox:          Disabled                                           │   │
│ └───────────────────────────────────────────────────────────────────────┘   │
│                                                                             │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_autocomplete_commands(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│ ┌─ Commands ──────────────────────────────────────────────────────┐         │
│ │ > /help      - Show help information                            │         │
│ │   /model     - Switch to a model                                │         │
│ │   /models    - List available models                            │         │
│ │   /new       - Start a new session                              │         │
│ │   /clear     - Clear current conversation                       │         │
│ │   /session   - Show current session info                        │         │
│ │   /export    - Export session to file                           │         │
│ │   /quit      - Quit the application                             │         │
│ └─────────────────────────────────────────────────────────────────┘         │
├─────────────────────────────────────────────────────────────────────────────┤
│ > /_                                                                        │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_autocomplete_filtered(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│ ┌─ Commands ──────────────────────────────────────────────────────┐         │
│ │ > /model     - Switch to a model                                │         │
│ │   /models    - List available models                            │         │
│ └─────────────────────────────────────────────────────────────────┘         │
├─────────────────────────────────────────────────────────────────────────────┤
│ > /mod_                                                                     │
╰─────────────────────────────────────────────────────────────────────────────╯

Filtering: "mod" matches 2 commands
"#
        .to_string()
    }

    fn mock_autocomplete_mentions(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│ ┌─ Mentions ──────────────────────────────────────────────────────┐         │
│ │ > # file      - Add a file to context                           │         │
│ │   + folder    - Add folder contents                             │         │
│ │   @ url       - Fetch URL content                               │         │
│ │   * git       - Git repository info                             │         │
│ │   > terminal  - Recent terminal output                          │         │
│ │   ! problems  - LSP diagnostics                                 │         │
│ │   | tree      - Directory tree                                  │         │
│ └─────────────────────────────────────────────────────────────────┘         │
├─────────────────────────────────────────────────────────────────────────────┤
│ > @_                                                                        │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_autocomplete_scroll(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│ ┌─ Commands ──────────────────────────────────────────────────────┐         │
│ │ > /help      - Show help information                           │█│       │
│ │   /model     - Switch to a model                               │ │       │
│ │   /models    - List available models                           │ │       │
│ │   /new       - Start a new session                             │ │       │
│ │   /clear     - Clear current conversation                      │ │       │
│ │   /session   - Show current session info                       │ │       │
│ │   /export    - Export session to file                          │ │       │
│ │   /quit      - Quit the application                            │▄│       │
│ └─────────────────────────────────────────────────────────────────┘         │
│   + 42 more commands (scroll to see)                                        │
├─────────────────────────────────────────────────────────────────────────────┤
│ > /_                                                                        │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_autocomplete_selected(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│ ┌─ Commands ──────────────────────────────────────────────────────┐         │
│ │   /help      - Show help information                            │         │
│ │   /model     - Switch to a model                                │         │
│ │ █ /models    - List available models                 [SELECTED] │         │
│ │   /new       - Start a new session                              │         │
│ │   /clear     - Clear current conversation                       │         │
│ └─────────────────────────────────────────────────────────────────┘         │
├─────────────────────────────────────────────────────────────────────────────┤
│ > /mod_                                                                     │
├─────────────────────────────────────────────────────────────────────────────┤
│ ↑↓ navigate · Tab/Enter select · Esc cancel                                 │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_model_picker(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│                     ╭─ Select Model ────────────────────╮                   │
│                     │                                   │                   │
│                     │  Search: _                        │                   │
│                     │                                   │                   │
│                     │  ┌─ OpenAI ─────────────────────┐ │                   │
│                     │  │ > gpt-4                      │ │                   │
│                     │  │   gpt-4-turbo                │ │                   │
│                     │  │   gpt-3.5-turbo              │ │                   │
│                     │  └──────────────────────────────┘ │                   │
│                     │                                   │                   │
│                     │  ┌─ Anthropic ──────────────────┐ │                   │
│                     │  │   claude-3-opus              │ │                   │
│                     │  │   claude-3-sonnet            │ │                   │
│                     │  │   claude-3-haiku             │ │                   │
│                     │  └──────────────────────────────┘ │                   │
│                     │                                   │                   │
│                     │        [Enter to select]          │                   │
│                     ╰───────────────────────────────────╯                   │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_command_palette(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│                  ╭─ Command Palette ─────────────────────╮                  │
│                  │                                       │                  │
│                  │  > _                                  │                  │
│                  │                                       │                  │
│                  │  Recent:                              │                  │
│                  │    /model gpt-4                       │                  │
│                  │    /clear                             │                  │
│                  │    /help commands                     │                  │
│                  │                                       │                  │
│                  │  All Commands:                        │                  │
│                  │    /help       Show help              │                  │
│                  │    /new        New session            │                  │
│                  │    /model      Switch model           │                  │
│                  │    /export     Export session         │                  │
│                  │    ...                                │                  │
│                  │                                       │                  │
│                  │    [Ctrl+K to close]                  │                  │
│                  ╰───────────────────────────────────────╯                  │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_export_modal(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│                    ╭─ Export Session ────────────────────╮                  │
│                    │                                     │                  │
│                    │  Format:                            │                  │
│                    │    (•) Markdown                     │                  │
│                    │    ( ) JSON                         │                  │
│                    │    ( ) Plain Text                   │                  │
│                    │                                     │                  │
│                    │  Filename:                          │                  │
│                    │    [session_2024-01-15.md        ]  │                  │
│                    │                                     │                  │
│                    │  Include:                           │                  │
│                    │    [x] Messages                     │                  │
│                    │    [x] Tool outputs                 │                  │
│                    │    [ ] Timestamps                   │                  │
│                    │                                     │                  │
│                    │    [Cancel]        [Export]         │                  │
│                    ╰─────────────────────────────────────╯                  │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_form_modal(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│                    ╭─ Rename Session ────────────────────╮                  │
│                    │                                     │                  │
│                    │  Session Name:                      │                  │
│                    │  [Project Analysis______________ ]  │                  │
│                    │                                     │                  │
│                    │  Description (optional):            │                  │
│                    │  [_________________________________]│                  │
│                    │  [_________________________________]│                  │
│                    │                                     │                  │
│                    │    [Cancel]         [Save]          │                  │
│                    ╰─────────────────────────────────────╯                  │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_streaming_started(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│ > Analyze the project structure and suggest improvements                    │
│                                                                             │
│ ✽ Thinking...                                                               │
│                                                                             │
│                                                                             │
├─────────────────────────────────────────────────────────────────────────────┤
│ > _                                                                         │
├─────────────────────────────────────────────────────────────────────────────┤
│ Esc to interrupt · 0s elapsed                                  [STREAMING] │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_streaming_progress(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│ > Analyze the project structure                                             │
│                                                                             │
│ Based on my analysis, I can see several areas for improvement:              │
│                                                                             │
│ 1. **Code Organization**: The codebase follows a modular structure          │
│    but could benefit from clearer separation of concerns...█                │
│                                                                             │
│                                                                             │
├─────────────────────────────────────────────────────────────────────────────┤
│ > _                                                                         │
├─────────────────────────────────────────────────────────────────────────────┤
│ Esc to interrupt · 3s elapsed                                  [STREAMING] │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_streaming_spinner(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│ > Run the tests and show me the results                                     │
│                                                                             │
│ ✽ Working... (12s)                                                          │
│                                                                             │
│   ▸ cargo test --workspace                                                  │
│                                                                             │
├─────────────────────────────────────────────────────────────────────────────┤
│ > _                                                                         │
├─────────────────────────────────────────────────────────────────────────────┤
│ Esc to interrupt                                               [STREAMING] │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_streaming_completed(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│ > Analyze the project structure                                             │
│                                                                             │
│ Based on my analysis, here are the key findings:                            │
│                                                                             │
│ 1. **Architecture**: Well-structured monorepo with clear crate boundaries   │
│ 2. **Testing**: Good coverage in core modules, could improve TUI tests      │
│ 3. **Documentation**: Comprehensive doc comments, AGENTS.md is helpful      │
│                                                                             │
│ Would you like me to elaborate on any of these points?                      │
│                                                                             │
├─────────────────────────────────────────────────────────────────────────────┤
│ > _                                                                         │
├─────────────────────────────────────────────────────────────────────────────┤
│ Enter submit · Ctrl+K palette · ? help                          [ASK MODE] │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_tool_pending(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│ > Read the main.rs file                                                     │
│                                                                             │
│ ┌─ Tool: read_file ──────────────────────────────────────────── PENDING ┐   │
│ │  path: "src/main.rs"                                                  │   │
│ │                                                                       │   │
│ │  ○ Waiting to execute...                                              │   │
│ └───────────────────────────────────────────────────────────────────────┘   │
│                                                                             │
├─────────────────────────────────────────────────────────────────────────────┤
│ > _                                                                         │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_tool_running(&self) -> String {
        // Tool spinner uses half-circle rotation: ◐ ◑ ◒ ◓
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│ > Run cargo build                                                           │
│                                                                             │
│ ◐ execute cargo build --release                                             │
│   │ Compiling cortex-core v0.1.0                                            │
│   │ Compiling cortex-tui v0.1.0                                             │
│   │ Building [=====>                    ] 23/89                             │
│                                                                             │
├─────────────────────────────────────────────────────────────────────────────┤
│ > _                                                                         │
├─────────────────────────────────────────────────────────────────────────────┤
│ Esc to interrupt                                               [STREAMING] │
╰─────────────────────────────────────────────────────────────────────────────╯

Tool spinner: ◐ ◑ ◒ ◓ (half-circle rotation)
Status dots: ○ pending, ◐◑◒◓ running, ● completed/failed
"#
        .to_string()
    }

    fn mock_tool_completed(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│ > Read the config file                                                      │
│                                                                             │
│ ● read_file config.toml                                                     │
│                                                                             │
│ The configuration file contains the following settings:                     │
│ - Database connection string                                                │
│ - API keys for external services                                            │
│ - Feature flags                                                             │
│                                                                             │
├─────────────────────────────────────────────────────────────────────────────┤
│ > _                                                                         │
├─────────────────────────────────────────────────────────────────────────────┤
│ Enter submit · Ctrl+K palette · ? help                          [ASK MODE] │
╰─────────────────────────────────────────────────────────────────────────────╯

Status: ● = completed (green), ○ = pending (yellow)
"#
        .to_string()
    }

    fn mock_tool_failed(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│ > Try to run the nonexistent script                                         │
│                                                                             │
│ ┌─ Tool: execute ─────────────────────────────────────────────── FAILED ┐   │
│ │  command: "./run-tests.sh"                                        ✗   │   │
│ │                                                                       │   │
│ │  Error: Command failed with exit code 127                             │   │
│ │         sh: ./run-tests.sh: No such file or directory                 │   │
│ │                                                                       │   │
│ │  [e] expand output                                                    │   │
│ └───────────────────────────────────────────────────────────────────────┘   │
│                                                                             │
│ The script doesn't exist. Would you like me to create it?                   │
│                                                                             │
├─────────────────────────────────────────────────────────────────────────────┤
│ > _                                                                         │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_tool_collapsed(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│ > Read multiple files                                                       │
│                                                                             │
│ ▶ read_file("src/main.rs") ✓                                  [e] expand   │
│ ▶ read_file("src/lib.rs") ✓                                   [e] expand   │
│ ▶ read_file("Cargo.toml") ✓                                   [e] expand   │
│                                                                             │
│ I've read all three files. Here's a summary...                              │
│                                                                             │
├─────────────────────────────────────────────────────────────────────────────┤
│ > _                                                                         │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_tool_expanded(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│ > Read the main file                                                        │
│                                                                             │
│ ┌─ Tool: read_file ─────────────────────────────────────────── COMPLETE ┐   │
│ │  path: "src/main.rs"                                              ✓   │   │
│ ├───────────────────────────────────────────────────────────────────────┤   │
│ │  Output:                                                              │   │
│ │  ┌────────────────────────────────────────────────────────────────┐   │   │
│ │  │ 1 │ use cortex_tui::run;                                       │   │   │
│ │  │ 2 │                                                            │   │   │
│ │  │ 3 │ #[tokio::main]                                             │   │   │
│ │  │ 4 │ async fn main() -> anyhow::Result<()> {                    │   │   │
│ │  │ 5 │     run().await                                            │   │   │
│ │  │ 6 │ }                                                          │   │   │
│ │  └────────────────────────────────────────────────────────────────┘   │   │
│ │                                                                       │   │
│ │  [e] collapse                                                         │   │
│ └───────────────────────────────────────────────────────────────────────┘   │
│                                                                             │
├─────────────────────────────────────────────────────────────────────────────┤
│ > _                                                                         │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_tool_multiple(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│ > Analyze the codebase and run tests                                        │
│                                                                             │
│ ● read_file src/lib.rs                                                      │
│ ◐ execute cargo test                                                        │
│   │ Running... (8s)                                                         │
│ ○ write_file ANALYSIS.md                                                    │
│                                                                             │
│ Running tests now. Once complete, I'll write the analysis...                │
│                                                                             │
├─────────────────────────────────────────────────────────────────────────────┤
│ > _                                                                         │
├─────────────────────────────────────────────────────────────────────────────┤
│ Esc to interrupt                                               [STREAMING] │
╰─────────────────────────────────────────────────────────────────────────────╯

Status: ● completed, ◐ running (animated), ○ pending
"#
        .to_string()
    }

    fn mock_approval_simple(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│                        ╭─ Approval Required ─────────────╮                  │
│                        │                                 │                  │
│                        │  Tool: execute                  │                  │
│                        │                                 │                  │
│                        │  Arguments:                     │                  │
│                        │    command: "rm -rf ./build"    │                  │
│                        │                                 │                  │
│                        │  ────────────────────────────   │                  │
│                        │                                 │                  │
│                        │  [y] Approve   [n] Reject       │                  │
│                        │  [s] Approve for session        │                  │
│                        │  [a] Always allow this tool     │                  │
│                        │                                 │                  │
│                        ╰─────────────────────────────────╯                  │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_approval_diff(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│                     ╭─ Approval Required ────────────────────╮              │
│                     │                                        │              │
│                     │  Tool: write_file                      │              │
│                     │  Path: src/main.rs                     │              │
│                     │                                        │              │
│                     │  ┌─ Diff Preview ───────────────────┐  │              │
│                     │  │ @@ -1,5 +1,7 @@                  │  │              │
│                     │  │  use cortex_tui::run;            │  │              │
│                     │  │                                  │  │              │
│                     │  │ +use tracing::info;              │  │              │
│                     │  │ +                                │  │              │
│                     │  │  #[tokio::main]                  │  │              │
│                     │  │  async fn main() -> Result<()> { │  │              │
│                     │  │ +    info!("Starting...");       │  │              │
│                     │  │      run().await                 │  │              │
│                     │  │  }                               │  │              │
│                     │  └──────────────────────────────────┘  │              │
│                     │                                        │              │
│                     │  [y] Approve  [n] Reject  [d] Full diff│              │
│                     ╰────────────────────────────────────────╯              │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_approval_dangerous(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│               ╭─ [DANGER] DANGEROUS OPERATION ───────────────╮              │
│               │                                              │              │
│               │  Tool: execute                               │              │
│               │                                              │              │
│               │  Command: sudo rm -rf /var/log/*             │              │
│               │                                              │              │
│               │  [WARN] WARNING: This command will permanently│             │
│               │     delete system log files with elevated    │              │
│               │     privileges. This action cannot be undone.│              │
│               │                                              │              │
│               │  Are you SURE you want to proceed?           │              │
│               │                                              │              │
│               │     [y] Yes, I understand the risks          │              │
│               │     [n] No, cancel this operation            │              │
│               │                                              │              │
│               ╰──────────────────────────────────────────────╯              │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_approval_modes(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│                     ╭─ Approval Required ────────────────────╮              │
│                     │                                        │              │
│                     │  Tool: read_file                       │              │
│                     │  Path: /etc/hosts                      │              │
│                     │                                        │              │
│                     │  Select approval mode:                 │              │
│                     │                                        │              │
│                     │  [y] Approve once                      │              │
│                     │      Execute this specific call        │              │
│                     │                                        │              │
│                     │  [s] Approve for session               │              │
│                     │      Auto-approve read_file this       │              │
│                     │      session only                      │              │
│                     │                                        │              │
│                     │  [a] Always allow                      │              │
│                     │      Add read_file to trusted tools    │              │
│                     │                                        │              │
│                     │  [n] Reject                            │              │
│                     │                                        │              │
│                     ╰────────────────────────────────────────╯              │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_permission_high(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│ cortex                                                   [HIGH SECURITY]   │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│ Permission Mode: HIGH (Ask)                                                 │
│                                                                             │
│ ┌─ Active Rules ────────────────────────────────────────────────────────┐   │
│ │ • All tool executions require approval                                │   │
│ │ • File writes always prompt                                           │   │
│ │ • Command execution always prompts                                    │   │
│ │ • Network requests always prompt                                      │   │
│ └───────────────────────────────────────────────────────────────────────┘   │
│                                                                             │
│ Press Tab to cycle: HIGH → MEDIUM → LOW → YOLO → HIGH                       │
│                                                                             │
├─────────────────────────────────────────────────────────────────────────────┤
│ > _                                                                         │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_permission_medium(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│ cortex                                                        [⚡ MEDIUM]  │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│ Permission Mode: MEDIUM                                                     │
│                                                                             │
│ ┌─ Active Rules ────────────────────────────────────────────────────────┐   │
│ │ • Read operations auto-approved                                       │   │
│ │ • File writes require approval                                        │   │
│ │ • Safe commands auto-approved                                         │   │
│ │ • Dangerous commands require approval                                 │   │
│ └───────────────────────────────────────────────────────────────────────┘   │
│                                                                             │
├─────────────────────────────────────────────────────────────────────────────┤
│ > _                                                                         │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_permission_low(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│ cortex                                                            [✓ LOW]  │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│ Permission Mode: LOW (Auto)                                                 │
│                                                                             │
│ ┌─ Active Rules ────────────────────────────────────────────────────────┐   │
│ │ • Most operations auto-approved                                       │   │
│ │ • Only dangerous operations prompt                                    │   │
│ │ • System modifications prompt                                         │   │
│ └───────────────────────────────────────────────────────────────────────┘   │
│                                                                             │
├─────────────────────────────────────────────────────────────────────────────┤
│ > _                                                                         │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_permission_yolo(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│ cortex                                                          [⚡ YOLO]  │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│ Permission Mode: YOLO (All Auto-Approved)                                   │
│                                                                             │
│ [WARN] WARNING: All tool executions will be automatically approved!         │
│                                                                             │
│ ┌─ Active Rules ────────────────────────────────────────────────────────┐   │
│ │ • ALL operations auto-approved                                        │   │
│ │ • No prompts for any tool execution                                   │   │
│ │ • USE WITH CAUTION                                                    │   │
│ └───────────────────────────────────────────────────────────────────────┘   │
│                                                                             │
├─────────────────────────────────────────────────────────────────────────────┤
│ > _                                                                         │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_message_user(&self) -> String {
        "> How do I implement a binary search in Rust?\n".to_string()
    }

    fn mock_message_assistant(&self) -> String {
        r#"Here's how to implement binary search in Rust:

```rust
fn binary_search<T: Ord>(arr: &[T], target: &T) -> Option<usize> {
    let mut left = 0;
    let mut right = arr.len();
    
    while left < right {
        let mid = left + (right - left) / 2;
        match arr[mid].cmp(target) {
            Ordering::Less => left = mid + 1,
            Ordering::Greater => right = mid,
            Ordering::Equal => return Some(mid),
        }
    }
    None
}
```

This implementation has O(log n) time complexity."#
            .to_string()
    }

    fn mock_message_long(&self) -> String {
        "Lorem ipsum dolor sit amet, consectetur adipiscing elit. Sed do eiusmod tempor incididunt ut labore et dolore magna aliqua. Ut enim ad minim veniam, quis nostrud exercitation ullamco laboris nisi ut aliquip ex ea commodo consequat. Duis aute irure dolor in reprehenderit in voluptate velit esse cillum dolore eu fugiat nulla pariatur. Excepteur sint occaecat cupidatat non proident, sunt in culpa qui officia deserunt mollit anim id est laborum. Sed ut perspiciatis unde omnis iste natus error sit voluptatem accusantium doloremque laudantium, totam rem aperiam, eaque ipsa quae ab illo inventore veritatis et quasi architecto beatae vitae dicta sunt explicabo.".to_string()
    }

    fn mock_message_code(&self) -> String {
        r#"Here's a code example:

```rust
fn main() {
    println!("Hello, world!");
}
```

And some Python:

```python
def greet(name):
    return f"Hello, {name}!"
```"#
            .to_string()
    }

    fn mock_message_markdown(&self) -> String {
        r#"# Heading 1

This is a paragraph with **bold** and *italic* text.

## Lists

- Item 1
- Item 2
  - Nested item

1. Numbered
2. List

> This is a blockquote

`inline code` and [links](https://example.com)"#
            .to_string()
    }

    fn mock_error_toast(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│                                                                             │
│  ┌─ [ERROR] ─────────────────────────────────────────────────────────────┐  │
│  │ Failed to connect to API: Connection refused                          │  │
│  │                                                                       │  │
│  │ Check your internet connection and try again.                         │  │
│  └───────────────────────────────────────────────────────────────────────┘  │
│                                                                             │
├─────────────────────────────────────────────────────────────────────────────┤
│ > _                                                                         │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_error_streaming(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│ > Tell me about Rust                                                        │
│                                                                             │
│ Rust is a systems programming language that...                              │
│                                                                             │
│ [ERROR] Streaming Error: Connection reset by peer                           │
│                                                                             │
│    The response was interrupted. You can:                                   │
│    • Press Enter to retry                                                   │
│    • Type a new message                                                     │
│                                                                             │
├─────────────────────────────────────────────────────────────────────────────┤
│ > _                                                                         │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_error_connection(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│                                                                             │
│                         [ERROR] Connection Error                            │
│                                                                             │
│              Unable to reach the Cortex API servers.                        │
│                                                                             │
│              Please check:                                                  │
│              • Your internet connection                                     │
│              • Firewall settings                                            │
│              • API endpoint configuration                                   │
│                                                                             │
│              Error: DNS resolution failed for api.cortex.ai                 │
│                                                                             │
│                        [Retry]    [Settings]                                │
│                                                                             │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_warning_toast(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│                                                                             │
│  ┌─ [WARN] Warning ──────────────────────────────────────────────────────┐  │
│  │ Rate limit approaching: 85% of quota used                             │  │
│  │                                                                       │  │
│  │ Consider upgrading your plan for higher limits.                       │  │
│  └───────────────────────────────────────────────────────────────────────┘  │
│                                                                             │
├─────────────────────────────────────────────────────────────────────────────┤
│ > _                                                                         │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_info_toast(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│                                                                             │
│  ┌─ [INFO] ──────────────────────────────────────────────────────────────┐  │
│  │ Session exported to ~/exports/session_2024-01-15.md                   │  │
│  └───────────────────────────────────────────────────────────────────────┘  │
│                                                                             │
├─────────────────────────────────────────────────────────────────────────────┤
│ > _                                                                         │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_sidebar_visible(&self) -> String {
        r#"
╭────────────────────────╮╭───────────────────────────────────────────────────╮
│ Sessions               ││ > Hello!                                          │
│ ───────────────────────││                                                   │
│ > Project Analysis     ││ Hi! How can I help you today?                     │
│   Code Review          ││                                                   │
│   Bug Investigation    ││                                                   │
│   Documentation        ││                                                   │
│                        │├───────────────────────────────────────────────────┤
│                        ││ > _                                               │
│                        │├───────────────────────────────────────────────────┤
│ [Ctrl+N] New Session   ││ Enter submit · Ctrl+B hide sidebar                │
╰────────────────────────╯╰───────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_sidebar_hidden(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│ > Hello!                                                                    │
│                                                                             │
│ Hi! How can I help you today?                                               │
│                                                                             │
│                                                                             │
│                                                                             │
├─────────────────────────────────────────────────────────────────────────────┤
│ > _                                                                         │
├─────────────────────────────────────────────────────────────────────────────┤
│ Enter submit · Ctrl+B show sidebar                                          │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_sidebar_sessions(&self) -> String {
        r#"
╭────────────────────────╮╭───────────────────────────────────────────────────╮
│ Sessions           (5) ││                                                   │
│ ───────────────────────││ Select a session or start a new one               │
│ ★ Project Analysis     ││                                                   │
│   Today 14:30          ││                                                   │
│ ───────────────────────││                                                   │
│   Code Review          ││                                                   │
│   Today 10:15          ││                                                   │
│ ───────────────────────││                                                   │
│   Bug Investigation    ││                                                   │
│   Yesterday            ││                                                   │
│ ───────────────────────││                                                   │
│   Documentation        ││                                                   │
│   2 days ago           ││                                                   │
│ ───────────────────────││                                                   │
│   Refactoring Plan     ││                                                   │
│   1 week ago           │├───────────────────────────────────────────────────┤
│                        ││ Enter: load · d: delete · r: rename               │
╰────────────────────────╯╰───────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_sidebar_selected(&self) -> String {
        r#"
╭────────────────────────╮╭───────────────────────────────────────────────────╮
│ Sessions           (5) ││                                                   │
│ ───────────────────────││ Session: Code Review                              │
│   Project Analysis     ││ Created: Today 10:15                              │
│   Today 14:30          ││ Messages: 12                                      │
│ ───────────────────────││                                                   │
│ █ Code Review        ◀ ││ Last message:                                     │
│   Today 10:15          ││ "The refactoring looks good..."                   │
│ ───────────────────────││                                                   │
│   Bug Investigation    ││                                                   │
│   Yesterday            ││                                                   │
│ ───────────────────────││                                                   │
│                        │├───────────────────────────────────────────────────┤
│                        ││ Enter: load · d: delete · r: rename               │
╰────────────────────────╯╰───────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_question_single(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│                      ╭─ Question ─────────────────────╮                     │
│                      │                                │                     │
│                      │  How would you like to proceed │                     │
│                      │  with the refactoring?         │                     │
│                      │                                │                     │
│                      │  ○ Apply all changes           │                     │
│                      │  ● Review each change          │                     │
│                      │  ○ Show diff only              │                     │
│                      │  ○ Cancel                      │                     │
│                      │                                │                     │
│                      │    [Enter to confirm]          │                     │
│                      ╰────────────────────────────────╯                     │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_question_multiple(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│                   ╭─ Question ──────────────────────────╮                   │
│                   │                                     │                   │
│                   │  Which files should I modify?       │                   │
│                   │  (Select multiple with Space)       │                   │
│                   │                                     │                   │
│                   │  [x] src/main.rs                    │                   │
│                   │  [x] src/lib.rs                     │                   │
│                   │  [ ] src/config.rs                  │                   │
│                   │  [x] tests/integration.rs           │                   │
│                   │  [ ] Cargo.toml                     │                   │
│                   │                                     │                   │
│                   │    [Space toggle · Enter confirm]   │                   │
│                   ╰─────────────────────────────────────╯                   │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_question_text(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│                   ╭─ Question ──────────────────────────╮                   │
│                   │                                     │                   │
│                   │  What should the new function be    │                   │
│                   │  called?                            │                   │
│                   │                                     │                   │
│                   │  [process_data___________________]  │                   │
│                   │                                     │                   │
│                   │    [Enter to confirm]               │                   │
│                   ╰─────────────────────────────────────╯                   │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_question_tabs(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│               ╭─ Configuration Wizard ─────────────────────╮                │
│               │                                            │                │
│               │  [General]  [Model]  [Security]  [Advanced]│                │
│               │  ─────────────────────────────────────────  │               │
│               │                                            │                │
│               │  General Settings (1/4)                    │                │
│               │                                            │                │
│               │  Theme:                                    │                │
│               │    (•) Dark                                │                │
│               │    ( ) Light                               │                │
│               │    ( ) System                              │                │
│               │                                            │                │
│               │  Show timestamps:  [x]                     │                │
│               │                                            │                │
│               │    [← Back]  [Next →]                      │                │
│               ╰────────────────────────────────────────────╯                │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_input_empty(&self) -> String {
        r#"
├─────────────────────────────────────────────────────────────────────────────┤
│ > _                                                                         │
├─────────────────────────────────────────────────────────────────────────────┤
│ Type a message or /command                                                  │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_input_text(&self) -> String {
        r#"
├─────────────────────────────────────────────────────────────────────────────┤
│ > How do I implement a binary search?_                                      │
├─────────────────────────────────────────────────────────────────────────────┤
│ Enter to submit · Shift+Enter for newline                                   │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_input_multiline(&self) -> String {
        r#"
├─────────────────────────────────────────────────────────────────────────────┤
│ > Here is my code:                                                          │
│   ```rust                                                                   │
│   fn main() {                                                               │
│       println!("Hello");                                                    │
│   }                                                                         │
│   ```                                                                       │
│   Can you review it?_                                                       │
├─────────────────────────────────────────────────────────────────────────────┤
│ Enter to submit · Shift+Enter for newline                                   │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_input_cursor(&self) -> String {
        r#"
├─────────────────────────────────────────────────────────────────────────────┤
│ > How do I impl█ment this?                                                  │
│                 ↑                                                           │
│              cursor                                                         │
├─────────────────────────────────────────────────────────────────────────────┤
│ ←→ move cursor · Ctrl+A start · Ctrl+E end                                  │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_input_command(&self) -> String {
        r#"
├─────────────────────────────────────────────────────────────────────────────┤
│ > /mod_                                                                     │
│                                                                             │
│   ┌─ Commands ──────────────────────────────────────────────────────────┐   │
│   │ > /model     - Switch to a model                                    │   │
│   │   /models    - List available models                                │   │
│   └─────────────────────────────────────────────────────────────────────┘   │
├─────────────────────────────────────────────────────────────────────────────┤
│ Tab to complete · Enter to select                                           │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_scroll_top(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│ ▲ TOP OF CONVERSATION                                                    ▲  │
│ ─────────────────────────────────────────────────────────────────────────── │
│                                                                             │
│ > Hello, I need help with Rust                                      [10:00] │
│                                                                             │
│ Hi! I'd be happy to help with Rust. What would you like to know?    [10:00] │
│                                                                             │
│ > How do I handle errors?                                           [10:01] │
│                                                                             │
│ In Rust, error handling is done using the Result type...            [10:01] │
│                                                                             │
│                                                    ↓ Scroll for more (g/G) │
├─────────────────────────────────────────────────────────────────────────────┤
│ > _                                                                         │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_scroll_bottom(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│                                                    ↑ Scroll for more (g/G) │
│                                                                             │
│ > What about async/await?                                           [10:15] │
│                                                                             │
│ Rust's async/await syntax allows writing asynchronous code that     [10:15] │
│ looks synchronous. Here's how it works...                                   │
│                                                                             │
│ > Thanks, that helps!                                               [10:16] │
│                                                                             │
│ You're welcome! Let me know if you have more questions.             [10:16] │
│                                                                             │
│ ─────────────────────────────────────────────────────────────────────────── │
│ ▼ END OF CONVERSATION                                                    ▼  │
├─────────────────────────────────────────────────────────────────────────────┤
│ > _                                                                         │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_scroll_middle(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│                                                    ↑ Scroll for more (g/G) │
│                                                                             │
│ > How do I handle errors?                                           [10:01] │
│                                                                             │
│ In Rust, error handling is done using the Result type. The Result   [10:01] │
│ enum has two variants: Ok(value) for success and Err(error) for            │
│ failures...                                                                 │
│                                                                             │
│ > Can you show me an example?                                       [10:05] │
│                                                                             │
│ Sure! Here's a simple example...                                    [10:05] │
│                                                                             │
│                                                    ↓ Scroll for more (g/G) │
├─────────────────────────────────────────────────────────────────────────────┤
│ > _                                                                         │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_scrollbar_visible(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────┤
│ > Hello!                                                                   █│
│                                                                            █│
│ Hi! How can I help you today?                                              ▓│
│                                                                             │
│ > Can you explain Rust's ownership?                                         │
│                                                                             │
│ Of course! Rust's ownership system is one of its most unique               │
│ features. It consists of three main rules:                                  │
│                                                                             │
│ 1. Each value has an owner                                                  │
│ 2. There can only be one owner at a time                                   │
│ 3. When the owner goes out of scope, the value is dropped                  │
│                                                                            ░│
├─────────────────────────────────────────────────────────────────────────────┤
│ > _                                                                         │
╰─────────────────────────────────────────────────────────────────────────────╯

Scrollbar: █ = thumb position, ▓ = partial, ░ = track
"#
        .to_string()
    }

    fn mock_spinner_frame(&self, frame: u8) -> String {
        // Cortex TUI uses "breathing" spinner: · ✢ ✻ ✽ ✻ ✢ (ping-pong)
        let spinners = ["·", "✢", "✻", "✽", "✻", "✢"];
        let spinner = spinners[((frame as usize - 1) * 2) % spinners.len()];
        format!(
            r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│ > Analyze the codebase                                                      │
│                                                                             │
│ {} Working... (frame {})                                                    │
│                                                                             │
│                                                                             │
├─────────────────────────────────────────────────────────────────────────────┤
│ > _                                                                         │
╰─────────────────────────────────────────────────────────────────────────────╯

Breathing spinner frames: · ✢ ✻ ✽ ✻ ✢ (ping-pong pattern)
Current: {} (frame {}/6)
"#,
            spinner, frame, spinner, frame
        )
    }

    fn mock_brain_pulse(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│                                                                             │
│          %%#*##*****###@@            ✽ Thinking...                          │
│      @%***+****+++#+**#%#@@@@                                               │
│    @%*++*%#*+*+*#+++##*%%++@@@@      The brain ASCII art pulses with a      │
│ @%***+**+++***+*#++*****%%@@%*%@@    radial wave animation.                 │
│ %++****+##++*++*##******%@*#@%#@@@                                          │
│@#*#*++++@#****+++++*##++##%%%*#@@@@  Characters cycle through:              │
│%*++*+++***+*#*+++**++++**%@%#*%@@@@    . : - = + * #                        │
│@**+**+**+#*#+++#*+###*#####@@@@@@@@                                         │
│ ##@@%@@#+#**###%@@%%%%#####%@@@@@@@  Wave expands from center creating      │
│   @@@@ @@@@@#%@@@@@@%*+**#*#@@@@     a "neural activity" effect.            │
│           @@@@   @@%%@%%%%%%@@@                                             │
│                     @##@@@@@@                                               │
│                                                                             │
├─────────────────────────────────────────────────────────────────────────────┤
│ > _                                                                         │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    fn mock_typewriter(&self) -> String {
        r#"
╭─────────────────────────────────────────────────────────────────────────────╮
│ > Tell me about Rust                                                        │
│                                                                             │
│ Rust is a systems prog█                                                     │
│                        ↑                                                    │
│                   typewriter cursor                                         │
│                                                                             │
│ Text appears character by character with a blinking cursor,                 │
│ simulating typing. Speed adapts to streaming rate.                          │
│                                                                             │
│ Fast stream: characters appear quickly                                      │
│ Slow stream: more visible typing effect                                     │
│                                                                             │
├─────────────────────────────────────────────────────────────────────────────┤
│ > _                                                                         │
╰─────────────────────────────────────────────────────────────────────────────╯
"#
        .to_string()
    }

    /// Convert a scenario to markdown format.
    fn scenario_to_markdown(
        &self,
        scenario: &ScreenshotScenario,
        terminal: &MockTerminal,
    ) -> String {
        let mut md = String::new();

        // Header
        md.push_str(&format!("# {}\n\n", scenario.name));
        md.push_str(&format!("**Category:** {}\n\n", scenario.category));
        md.push_str(&format!("**Description:** {}\n\n", scenario.description));

        if !scenario.tags.is_empty() {
            md.push_str(&format!("**Tags:** {}\n\n", scenario.tags.join(", ")));
        }

        // Terminal size
        let (width, height) = terminal.size();
        md.push_str(&format!("**Terminal Size:** {}x{}\n\n", width, height));

        // ASCII capture
        md.push_str("## Screenshot\n\n");
        md.push_str("```\n");
        md.push_str(&terminal.snapshot().to_ascii(&self.capture_config));
        md.push_str("\n```\n\n");

        // Metadata
        md.push_str("## Scenario Details\n\n");
        md.push_str(&format!("- **ID:** `{}`\n", scenario.id));
        md.push_str(&format!("- **Category:** `{}`\n", scenario.category));
        md.push_str(&format!(
            "- **Generated:** {}\n",
            chrono::Utc::now().format("%Y-%m-%d %H:%M:%S UTC")
        ));

        md
    }

    /// Generate the index file.
    async fn generate_index(&self, result: &GeneratorResult) -> CaptureResult<()> {
        let mut index = String::new();

        index.push_str("# TUI Screenshots Index\n\n");
        index.push_str(&format!(
            "Generated: {}\n\n",
            chrono::Utc::now().format("%Y-%m-%d %H:%M:%S UTC")
        ));
        index.push_str(&format!("Total Screenshots: {}\n\n", result.success));

        // Group by category
        let mut by_category: HashMap<String, Vec<&ScreenshotScenario>> = HashMap::new();
        for scenario in &self.scenarios {
            by_category
                .entry(scenario.category.clone())
                .or_default()
                .push(scenario);
        }

        // Generate TOC
        index.push_str("## Table of Contents\n\n");
        for category in self.categories() {
            let count = by_category.get(&category).map(|v| v.len()).unwrap_or(0);
            index.push_str(&format!(
                "- [{}](#{}) ({} screenshots)\n",
                category,
                category.to_lowercase().replace(' ', "-"),
                count
            ));
        }
        index.push_str("\n---\n\n");

        // Generate sections
        for category in self.categories() {
            index.push_str(&format!("## {}\n\n", category));

            if let Some(scenarios) = by_category.get(&category) {
                for scenario in scenarios {
                    let filename = scenario.filename();
                    index.push_str(&format!(
                        "- [{}](./{}/{}) - {}\n",
                        scenario.name, category, filename, scenario.description
                    ));
                }
            }
            index.push_str("\n");
        }

        // Write index
        let index_path = self.config.output_dir.join("README.md");
        fs::write(&index_path, index).await?;

        Ok(())
    }
}

impl Default for ScreenshotGenerator {
    fn default() -> Self {
        Self::new()
    }
}

/// Run the screenshot generator with default settings.
pub async fn generate_all_screenshots() -> CaptureResult<GeneratorResult> {
    let generator = ScreenshotGenerator::new();
    generator.generate_all().await
}

/// Run the screenshot generator with custom output directory.
pub async fn generate_screenshots_to(
    output_dir: impl Into<PathBuf>,
) -> CaptureResult<GeneratorResult> {
    let config = GeneratorConfig::default().with_output_dir(output_dir);
    let generator = ScreenshotGenerator::with_config(config);
    generator.generate_all().await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scenario_filename() {
        let scenario =
            ScreenshotScenario::new("test_id", "Test Name", "Test Category", "Test description");
        assert_eq!(scenario.filename(), "test_category_test_id.md");
    }

    #[test]
    fn test_generator_has_scenarios() {
        let generator = ScreenshotGenerator::new();
        assert!(!generator.scenarios().is_empty());
    }

    #[test]
    fn test_generator_categories() {
        let generator = ScreenshotGenerator::new();
        let categories = generator.categories();
        assert!(categories.contains(&"views".to_string()));
        assert!(categories.contains(&"autocomplete".to_string()));
        assert!(categories.contains(&"modals".to_string()));
    }
}
