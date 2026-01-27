//! Key action mapping system for cortex-tui.
//!
//! This module defines all possible user actions, their contexts, and the mapping
//! from key events to actions. It provides a flexible keybinding system that supports
//! context-aware key mappings.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::fmt;
use uuid::Uuid;

// ============================================================================
// KeyAction - All possible user actions
// ============================================================================

/// All possible actions that can be triggered by keybindings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyAction {
    // === Core ===
    /// Quit the application.
    Quit,
    /// Show help overlay.
    Help,
    /// Cancel current operation or close modal.
    Cancel,

    // === Navigation ===
    /// Move focus to next element.
    FocusNext,
    /// Move focus to previous element.
    FocusPrev,
    /// Focus the input area.
    FocusInput,
    /// Focus the chat area.
    FocusChat,
    /// Focus the sidebar.
    FocusSidebar,

    // === Scrolling ===
    /// Scroll up one line.
    ScrollUp,
    /// Scroll down one line.
    ScrollDown,
    /// Scroll up one page.
    ScrollPageUp,
    /// Scroll down one page.
    ScrollPageDown,
    /// Scroll to the top.
    ScrollToTop,
    /// Scroll to the bottom.
    ScrollToBottom,

    // === Input ===
    /// Submit the current input.
    Submit,
    /// Insert a new line in input.
    NewLine,
    /// Clear the input.
    Clear,
    /// Navigate to previous input in history.
    HistoryPrev,
    /// Navigate to next input in history.
    HistoryNext,

    // === View ===
    /// Toggle sidebar visibility.
    ToggleSidebar,
    /// Toggle help view.
    ToggleHelp,
    /// Toggle settings view.
    ToggleSettings,

    // === Session ===
    /// Create a new session.
    NewSession,
    /// Load a specific session by ID.
    LoadSession(Uuid),
    /// Delete the current/selected session.
    DeleteSession,
    /// Rename the current/selected session.
    RenameSession,
    /// Export the current session.
    ExportSession,

    // === Model ===
    /// Open model switcher.
    SwitchModel,
    // SwitchProvider - removed: provider is now always "cortex"

    // === Cards (new minimalist UI) ===
    /// Open command palette.
    OpenCommandPalette,
    /// Open sessions card.
    OpenSessions,
    /// Open MCP servers card.
    OpenMcp,

    // === Transcript ===
    /// View the full conversation transcript.
    ViewTranscript,

    // === Edit ===
    /// Copy selection to clipboard.
    Copy,
    /// Paste from clipboard.
    Paste,
    /// Select all text.
    SelectAll,

    // === Approval ===
    /// Approve a pending request.
    Approve,
    /// Reject a pending request.
    Reject,
    /// Approve for the current session (auto-approve this tool for the session).
    ApproveSession,
    /// Approve always (add to always-allowed list).
    ApproveAlways,
    /// Approve all pending requests.
    ApproveAll,
    /// Reject all pending requests.
    RejectAll,
    /// View the diff for a pending change.
    ViewDiff,

    // === Tools ===
    /// Cancel the current tool execution.
    CancelTool,
    /// Retry the last tool execution.
    RetryTool,
    /// Cycle through permission modes (Yolo -> Low -> Medium -> High -> Yolo)
    CyclePermissionMode,
    /// Toggle tool call details (expand/collapse)
    ToggleToolDetails,

    // === Operation Mode ===
    /// Toggle operation mode (Build -> Plan -> Spec -> Build)
    ToggleOperationMode,
    /// Approve a spec plan and transition to build
    ApproveSpec,
    /// Reject a spec plan
    RejectSpec,

    // === Context ===
    /// Add a file to the context.
    AddFile,
    /// Add a folder to the context.
    AddFolder,
    /// Clear all context.
    ClearContext,

    // === Commands ===
    /// Execute a slash command.
    ExecuteSlashCommand(String),

    // === Backtracking ===
    /// Open the backtrack overlay (rewind session).
    OpenBacktrack,
    /// Confirm backtrack selection.
    ConfirmBacktrack,
    /// Cancel backtrack and close overlay.
    CancelBacktrack,
    /// Navigate to previous message in backtrack.
    BacktrackPrev,
    /// Navigate to next message in backtrack.
    BacktrackNext,
    /// Fork session from selected backtrack point.
    ForkSession,

    // === External Editor ===
    /// Open external editor for composing prompt (Ctrl+G).
    OpenExternalEditor,

    // === None ===
    /// No action (ignore key).
    None,
}

impl fmt::Display for KeyAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            // Core
            KeyAction::Quit => write!(f, "quit"),
            KeyAction::Help => write!(f, "help"),
            KeyAction::Cancel => write!(f, "cancel"),

            // Navigation
            KeyAction::FocusNext => write!(f, "focus_next"),
            KeyAction::FocusPrev => write!(f, "focus_prev"),
            KeyAction::FocusInput => write!(f, "focus_input"),
            KeyAction::FocusChat => write!(f, "focus_chat"),
            KeyAction::FocusSidebar => write!(f, "focus_sidebar"),

            // Scrolling
            KeyAction::ScrollUp => write!(f, "scroll_up"),
            KeyAction::ScrollDown => write!(f, "scroll_down"),
            KeyAction::ScrollPageUp => write!(f, "scroll_page_up"),
            KeyAction::ScrollPageDown => write!(f, "scroll_page_down"),
            KeyAction::ScrollToTop => write!(f, "scroll_to_top"),
            KeyAction::ScrollToBottom => write!(f, "scroll_to_bottom"),

            // Input
            KeyAction::Submit => write!(f, "submit"),
            KeyAction::NewLine => write!(f, "new_line"),
            KeyAction::Clear => write!(f, "clear"),
            KeyAction::HistoryPrev => write!(f, "history_prev"),
            KeyAction::HistoryNext => write!(f, "history_next"),

            // View
            KeyAction::ToggleSidebar => write!(f, "toggle_sidebar"),
            KeyAction::ToggleHelp => write!(f, "toggle_help"),
            KeyAction::ToggleSettings => write!(f, "toggle_settings"),

            // Session
            KeyAction::NewSession => write!(f, "new_session"),
            KeyAction::LoadSession(id) => write!(f, "load_session:{id}"),
            KeyAction::DeleteSession => write!(f, "delete_session"),
            KeyAction::RenameSession => write!(f, "rename_session"),
            KeyAction::ExportSession => write!(f, "export_session"),

            // Model
            KeyAction::SwitchModel => write!(f, "switch_model"),
            // SwitchProvider removed: provider is now always "cortex"

            // Cards
            KeyAction::OpenCommandPalette => write!(f, "open_command_palette"),
            KeyAction::OpenSessions => write!(f, "open_sessions"),
            KeyAction::OpenMcp => write!(f, "open_mcp"),

            // Transcript
            KeyAction::ViewTranscript => write!(f, "view_transcript"),

            // Edit
            KeyAction::Copy => write!(f, "copy"),
            KeyAction::Paste => write!(f, "paste"),
            KeyAction::SelectAll => write!(f, "select_all"),

            // Approval
            KeyAction::Approve => write!(f, "approve"),
            KeyAction::Reject => write!(f, "reject"),
            KeyAction::ApproveSession => write!(f, "approve_session"),
            KeyAction::ApproveAlways => write!(f, "approve_always"),
            KeyAction::ApproveAll => write!(f, "approve_all"),
            KeyAction::RejectAll => write!(f, "reject_all"),
            KeyAction::ViewDiff => write!(f, "view_diff"),

            // Tools
            KeyAction::CancelTool => write!(f, "cancel_tool"),
            KeyAction::RetryTool => write!(f, "retry_tool"),
            KeyAction::CyclePermissionMode => write!(f, "cycle_permission_mode"),
            KeyAction::ToggleToolDetails => write!(f, "toggle_tool_details"),

            // Operation Mode
            KeyAction::ToggleOperationMode => write!(f, "toggle_operation_mode"),
            KeyAction::ApproveSpec => write!(f, "approve_spec"),
            KeyAction::RejectSpec => write!(f, "reject_spec"),

            // Context
            KeyAction::AddFile => write!(f, "add_file"),
            KeyAction::AddFolder => write!(f, "add_folder"),
            KeyAction::ClearContext => write!(f, "clear_context"),

            // Commands
            KeyAction::ExecuteSlashCommand(cmd) => write!(f, "command:{cmd}"),

            // Backtracking
            KeyAction::OpenBacktrack => write!(f, "open_backtrack"),
            KeyAction::ConfirmBacktrack => write!(f, "confirm_backtrack"),
            KeyAction::CancelBacktrack => write!(f, "cancel_backtrack"),
            KeyAction::BacktrackPrev => write!(f, "backtrack_prev"),
            KeyAction::BacktrackNext => write!(f, "backtrack_next"),
            KeyAction::ForkSession => write!(f, "fork_session"),

            // External Editor
            KeyAction::OpenExternalEditor => write!(f, "open_external_editor"),

            // None
            KeyAction::None => write!(f, "none"),
        }
    }
}

impl std::str::FromStr for KeyAction {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        // Handle parameterized actions
        if let Some(rest) = s.strip_prefix("load_session:") {
            let id = Uuid::parse_str(rest).map_err(|e| format!("Invalid UUID: {e}"))?;
            return Ok(KeyAction::LoadSession(id));
        }
        if let Some(rest) = s.strip_prefix("command:") {
            return Ok(KeyAction::ExecuteSlashCommand(rest.to_string()));
        }

        match s {
            // Core
            "quit" => Ok(KeyAction::Quit),
            "help" => Ok(KeyAction::Help),
            "cancel" => Ok(KeyAction::Cancel),

            // Navigation
            "focus_next" => Ok(KeyAction::FocusNext),
            "focus_prev" => Ok(KeyAction::FocusPrev),
            "focus_input" => Ok(KeyAction::FocusInput),
            "focus_chat" => Ok(KeyAction::FocusChat),
            "focus_sidebar" => Ok(KeyAction::FocusSidebar),

            // Scrolling
            "scroll_up" => Ok(KeyAction::ScrollUp),
            "scroll_down" => Ok(KeyAction::ScrollDown),
            "scroll_page_up" => Ok(KeyAction::ScrollPageUp),
            "scroll_page_down" => Ok(KeyAction::ScrollPageDown),
            "scroll_to_top" => Ok(KeyAction::ScrollToTop),
            "scroll_to_bottom" => Ok(KeyAction::ScrollToBottom),

            // Input
            "submit" => Ok(KeyAction::Submit),
            "new_line" => Ok(KeyAction::NewLine),
            "clear" => Ok(KeyAction::Clear),
            "history_prev" => Ok(KeyAction::HistoryPrev),
            "history_next" => Ok(KeyAction::HistoryNext),

            // View
            "toggle_sidebar" => Ok(KeyAction::ToggleSidebar),
            "toggle_help" => Ok(KeyAction::ToggleHelp),
            "toggle_settings" => Ok(KeyAction::ToggleSettings),

            // Session
            "new_session" => Ok(KeyAction::NewSession),
            "delete_session" => Ok(KeyAction::DeleteSession),
            "rename_session" => Ok(KeyAction::RenameSession),
            "export_session" => Ok(KeyAction::ExportSession),

            // Model
            "switch_model" => Ok(KeyAction::SwitchModel),
            // "switch_provider" removed: provider is now always "cortex"

            // Cards
            "open_command_palette" => Ok(KeyAction::OpenCommandPalette),
            "open_sessions" => Ok(KeyAction::OpenSessions),
            "open_mcp" => Ok(KeyAction::OpenMcp),

            // Transcript
            "view_transcript" => Ok(KeyAction::ViewTranscript),

            // Edit
            "copy" => Ok(KeyAction::Copy),
            "paste" => Ok(KeyAction::Paste),
            "select_all" => Ok(KeyAction::SelectAll),

            // Approval
            "approve" => Ok(KeyAction::Approve),
            "reject" => Ok(KeyAction::Reject),
            "approve_session" => Ok(KeyAction::ApproveSession),
            "approve_always" => Ok(KeyAction::ApproveAlways),
            "approve_all" => Ok(KeyAction::ApproveAll),
            "reject_all" => Ok(KeyAction::RejectAll),
            "view_diff" => Ok(KeyAction::ViewDiff),

            // Tools
            "cancel_tool" => Ok(KeyAction::CancelTool),
            "retry_tool" => Ok(KeyAction::RetryTool),
            "cycle_permission_mode" => Ok(KeyAction::CyclePermissionMode),
            "toggle_tool_details" => Ok(KeyAction::ToggleToolDetails),

            // Operation Mode
            "toggle_operation_mode" => Ok(KeyAction::ToggleOperationMode),
            "approve_spec" => Ok(KeyAction::ApproveSpec),
            "reject_spec" => Ok(KeyAction::RejectSpec),

            // Context
            "add_file" => Ok(KeyAction::AddFile),
            "add_folder" => Ok(KeyAction::AddFolder),
            "clear_context" => Ok(KeyAction::ClearContext),

            // Backtracking
            "open_backtrack" => Ok(KeyAction::OpenBacktrack),
            "confirm_backtrack" => Ok(KeyAction::ConfirmBacktrack),
            "cancel_backtrack" => Ok(KeyAction::CancelBacktrack),
            "backtrack_prev" => Ok(KeyAction::BacktrackPrev),
            "backtrack_next" => Ok(KeyAction::BacktrackNext),
            "fork_session" => Ok(KeyAction::ForkSession),

            // External Editor
            "open_external_editor" => Ok(KeyAction::OpenExternalEditor),

            // None
            "none" => Ok(KeyAction::None),

            _ => Err(format!("Unknown action: {s}")),
        }
    }
}

impl KeyAction {
    /// Returns a human-readable description of this action.
    pub fn description(&self) -> &'static str {
        match self {
            // Core
            KeyAction::Quit => "Quit application",
            KeyAction::Help => "Show help",
            KeyAction::Cancel => "Cancel/close",

            // Navigation
            KeyAction::FocusNext => "Focus next element",
            KeyAction::FocusPrev => "Focus previous element",
            KeyAction::FocusInput => "Focus input",
            KeyAction::FocusChat => "Focus chat",
            KeyAction::FocusSidebar => "Focus sidebar",

            // Scrolling
            KeyAction::ScrollUp => "Scroll up",
            KeyAction::ScrollDown => "Scroll down",
            KeyAction::ScrollPageUp => "Page up",
            KeyAction::ScrollPageDown => "Page down",
            KeyAction::ScrollToTop => "Scroll to top",
            KeyAction::ScrollToBottom => "Scroll to bottom",

            // Input
            KeyAction::Submit => "Submit message",
            KeyAction::NewLine => "Insert new line",
            KeyAction::Clear => "Clear input",
            KeyAction::HistoryPrev => "Previous in history",
            KeyAction::HistoryNext => "Next in history",

            // View
            KeyAction::ToggleSidebar => "Toggle sidebar",
            KeyAction::ToggleHelp => "Toggle help",
            KeyAction::ToggleSettings => "Toggle settings",

            // Session
            KeyAction::NewSession => "New session",
            KeyAction::LoadSession(_) => "Load session",
            KeyAction::DeleteSession => "Delete session",
            KeyAction::RenameSession => "Rename session",
            KeyAction::ExportSession => "Export session",

            // Model
            KeyAction::SwitchModel => "Switch model",
            // SwitchProvider removed: provider is now always "cortex"

            // Cards
            KeyAction::OpenCommandPalette => "Open command palette",
            KeyAction::OpenSessions => "Open sessions",
            KeyAction::OpenMcp => "Open MCP servers",

            // Transcript
            KeyAction::ViewTranscript => "View transcript",

            // Edit
            KeyAction::Copy => "Copy",
            KeyAction::Paste => "Paste",
            KeyAction::SelectAll => "Select all",

            // Approval
            KeyAction::Approve => "Approve",
            KeyAction::Reject => "Reject",
            KeyAction::ApproveSession => "Approve for session",
            KeyAction::ApproveAlways => "Always allow",
            KeyAction::ApproveAll => "Approve all",
            KeyAction::RejectAll => "Reject all",
            KeyAction::ViewDiff => "View diff",

            // Tools
            KeyAction::CancelTool => "Cancel tool",
            KeyAction::RetryTool => "Retry tool",
            KeyAction::CyclePermissionMode => "Cycle permission mode",
            KeyAction::ToggleToolDetails => "Toggle tool details",

            // Operation Mode
            KeyAction::ToggleOperationMode => "Toggle operation mode",
            KeyAction::ApproveSpec => "Approve spec plan",
            KeyAction::RejectSpec => "Reject spec plan",

            // Context
            KeyAction::AddFile => "Add file",
            KeyAction::AddFolder => "Add folder",
            KeyAction::ClearContext => "Clear context",

            // Commands
            KeyAction::ExecuteSlashCommand(_) => "Execute command",

            // Backtracking
            KeyAction::OpenBacktrack => "Rewind session",
            KeyAction::ConfirmBacktrack => "Confirm rewind",
            KeyAction::CancelBacktrack => "Cancel rewind",
            KeyAction::BacktrackPrev => "Previous message",
            KeyAction::BacktrackNext => "Next message",
            KeyAction::ForkSession => "Fork session",

            // External Editor
            KeyAction::OpenExternalEditor => "Open external editor",

            // None
            KeyAction::None => "No action",
        }
    }

    /// Returns true if this action requires confirmation.
    pub fn requires_confirmation(&self) -> bool {
        matches!(
            self,
            KeyAction::Quit
                | KeyAction::DeleteSession
                | KeyAction::ClearContext
                | KeyAction::ApproveAll
                | KeyAction::RejectAll
        )
    }
}

// ============================================================================
// ActionContext - Context for key mappings
// ============================================================================

/// The context in which key bindings are evaluated.
///
/// Different contexts allow the same key to have different meanings
/// depending on what the user is focused on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActionContext {
    /// Global bindings, always active.
    Global,
    /// When input area is focused.
    Input,
    /// When chat area is focused.
    Chat,
    /// When sidebar is focused.
    Sidebar,
    /// When in approval modal.
    Approval,
    /// When in help view.
    Help,
}

impl fmt::Display for ActionContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ActionContext::Global => write!(f, "Global"),
            ActionContext::Input => write!(f, "Input"),
            ActionContext::Chat => write!(f, "Chat"),
            ActionContext::Sidebar => write!(f, "Sidebar"),
            ActionContext::Approval => write!(f, "Approval"),
            ActionContext::Help => write!(f, "Help"),
        }
    }
}

impl ActionContext {
    /// Returns all context variants.
    pub fn all() -> &'static [ActionContext] {
        &[
            ActionContext::Global,
            ActionContext::Input,
            ActionContext::Chat,
            ActionContext::Sidebar,
            ActionContext::Approval,
            ActionContext::Help,
        ]
    }
}

// ============================================================================
// KeyBinding - A single key binding
// ============================================================================

/// A key binding that maps a key event to an action in a specific context.
#[derive(Debug, Clone)]
pub struct KeyBinding {
    /// The key event that triggers this binding.
    pub key: KeyEvent,
    /// The action to perform.
    pub action: KeyAction,
    /// The context in which this binding is active.
    pub context: ActionContext,
    /// Human-readable description of the binding.
    pub description: &'static str,
}

impl KeyBinding {
    /// Create a new key binding.
    pub fn new(
        key: KeyEvent,
        action: KeyAction,
        context: ActionContext,
        description: &'static str,
    ) -> Self {
        Self {
            key,
            action,
            context,
            description,
        }
    }

    /// Create a global key binding.
    pub fn global(key: KeyEvent, action: KeyAction, description: &'static str) -> Self {
        Self::new(key, action, ActionContext::Global, description)
    }

    /// Create an input context key binding.
    pub fn input(key: KeyEvent, action: KeyAction, description: &'static str) -> Self {
        Self::new(key, action, ActionContext::Input, description)
    }

    /// Create a chat context key binding.
    pub fn chat(key: KeyEvent, action: KeyAction, description: &'static str) -> Self {
        Self::new(key, action, ActionContext::Chat, description)
    }

    /// Create a sidebar context key binding.
    pub fn sidebar(key: KeyEvent, action: KeyAction, description: &'static str) -> Self {
        Self::new(key, action, ActionContext::Sidebar, description)
    }

    /// Create an approval context key binding.
    pub fn approval(key: KeyEvent, action: KeyAction, description: &'static str) -> Self {
        Self::new(key, action, ActionContext::Approval, description)
    }

    /// Create a help context key binding.
    pub fn help(key: KeyEvent, action: KeyAction, description: &'static str) -> Self {
        Self::new(key, action, ActionContext::Help, description)
    }
}

// ============================================================================
// ActionMapper - Maps keys to actions
// ============================================================================

/// Maps key events to actions based on the current context.
///
/// The mapper holds all key bindings and provides efficient lookup
/// of actions for given key events and contexts.
#[derive(Debug)]
pub struct ActionMapper {
    /// All registered key bindings.
    bindings: Vec<KeyBinding>,
}

impl ActionMapper {
    /// Create a new empty action mapper.
    pub fn new() -> Self {
        Self {
            bindings: Vec::new(),
        }
    }

    /// Create an action mapper with default bindings.
    pub fn default_bindings() -> Self {
        let mut mapper = Self::new();

        // === Global bindings ===
        mapper.add_bindings(vec![
            // Quit (only Ctrl+Q, not Ctrl+C which is now Copy)
            KeyBinding::global(
                KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL),
                KeyAction::Quit,
                "Quit application",
            ),
            // Copy (Ctrl+C) - standard copy like most editors
            KeyBinding::global(
                KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
                KeyAction::Copy,
                "Copy selection",
            ),
            // Help
            KeyBinding::global(
                KeyEvent::new(KeyCode::Char('?'), KeyModifiers::NONE),
                KeyAction::Help,
                "Show help",
            ),
            KeyBinding::global(
                KeyEvent::new(KeyCode::F(1), KeyModifiers::NONE),
                KeyAction::Help,
                "Show help",
            ),
            // Cancel
            KeyBinding::global(
                KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE),
                KeyAction::Cancel,
                "Cancel/close",
            ),
            // Focus navigation
            KeyBinding::global(
                KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE),
                KeyAction::FocusNext,
                "Focus next element",
            ),
            KeyBinding::global(
                KeyEvent::new(KeyCode::BackTab, KeyModifiers::SHIFT),
                KeyAction::CyclePermissionMode,
                "Cycle permission mode",
            ),
            // Sidebar toggle (Ctrl+B only)
            KeyBinding::global(
                KeyEvent::new(KeyCode::Char('b'), KeyModifiers::CONTROL),
                KeyAction::ToggleSidebar,
                "Toggle sidebar",
            ),
            // Sessions card (Ctrl+S)
            KeyBinding::global(
                KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL),
                KeyAction::OpenSessions,
                "Open sessions",
            ),
            // New session
            KeyBinding::global(
                KeyEvent::new(KeyCode::Char('n'), KeyModifiers::CONTROL),
                KeyAction::NewSession,
                "New session",
            ),
            // Copy (Ctrl+Shift+C) - like terminal
            KeyBinding::global(
                KeyEvent::new(
                    KeyCode::Char('C'),
                    KeyModifiers::CONTROL.union(KeyModifiers::SHIFT),
                ),
                KeyAction::Copy,
                "Copy selection",
            ),
            // Paste (Ctrl+Shift+V) - like terminal
            KeyBinding::global(
                KeyEvent::new(
                    KeyCode::Char('V'),
                    KeyModifiers::CONTROL.union(KeyModifiers::SHIFT),
                ),
                KeyAction::Paste,
                "Paste from clipboard",
            ),
            // Model switching
            KeyBinding::global(
                KeyEvent::new(KeyCode::Char('m'), KeyModifiers::CONTROL),
                KeyAction::SwitchModel,
                "Switch model",
            ),
            // Focus shortcuts
            KeyBinding::global(
                KeyEvent::new(KeyCode::Char('i'), KeyModifiers::CONTROL),
                KeyAction::FocusInput,
                "Focus input",
            ),
            // === Card shortcuts (new minimalist UI) ===
            // Command palette
            KeyBinding::global(
                KeyEvent::new(KeyCode::Char('k'), KeyModifiers::CONTROL),
                KeyAction::OpenCommandPalette,
                "Open command palette",
            ),
            KeyBinding::global(
                KeyEvent::new(KeyCode::Char('p'), KeyModifiers::CONTROL),
                KeyAction::OpenCommandPalette,
                "Open command palette",
            ),
            // Sessions card
            KeyBinding::global(
                KeyEvent::new(KeyCode::Char('o'), KeyModifiers::CONTROL),
                KeyAction::OpenSessions,
                "Open sessions",
            ),
            // MCP servers card
            KeyBinding::global(
                KeyEvent::new(KeyCode::Char('e'), KeyModifiers::CONTROL),
                KeyAction::OpenMcp,
                "Open MCP servers",
            ),
            // View transcript
            KeyBinding::global(
                KeyEvent::new(KeyCode::Char('t'), KeyModifiers::CONTROL),
                KeyAction::ViewTranscript,
                "View transcript",
            ),
            // Provider switching (Ctrl+Shift+P) - REMOVED
            // Provider is now always "cortex", no need for provider picker
        ]);

        // === Input context bindings ===
        mapper.add_bindings(vec![
            // Submit
            KeyBinding::input(
                KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE),
                KeyAction::Submit,
                "Submit message",
            ),
            // New line (Shift+Enter)
            KeyBinding::input(
                KeyEvent::new(KeyCode::Enter, KeyModifiers::SHIFT),
                KeyAction::NewLine,
                "Insert new line",
            ),
            // History navigation
            KeyBinding::input(
                KeyEvent::new(KeyCode::Up, KeyModifiers::NONE),
                KeyAction::HistoryPrev,
                "Previous in history",
            ),
            KeyBinding::input(
                KeyEvent::new(KeyCode::Down, KeyModifiers::NONE),
                KeyAction::HistoryNext,
                "Next in history",
            ),
            // Clear input
            KeyBinding::input(
                KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL),
                KeyAction::Clear,
                "Clear input",
            ),
            KeyBinding::input(
                KeyEvent::new(KeyCode::Char('l'), KeyModifiers::CONTROL),
                KeyAction::Clear,
                "Clear input",
            ),
            // Paste
            KeyBinding::input(
                KeyEvent::new(KeyCode::Char('v'), KeyModifiers::CONTROL),
                KeyAction::Paste,
                "Paste from clipboard",
            ),
            // Select all
            KeyBinding::input(
                KeyEvent::new(KeyCode::Char('a'), KeyModifiers::CONTROL),
                KeyAction::SelectAll,
                "Select all",
            ),
        ]);

        // === Chat context bindings ===
        mapper.add_bindings(vec![
            // Vim-style scrolling
            KeyBinding::chat(
                KeyEvent::new(KeyCode::Char('j'), KeyModifiers::NONE),
                KeyAction::ScrollDown,
                "Scroll down",
            ),
            KeyBinding::chat(
                KeyEvent::new(KeyCode::Char('k'), KeyModifiers::NONE),
                KeyAction::ScrollUp,
                "Scroll up",
            ),
            // Arrow key scrolling
            KeyBinding::chat(
                KeyEvent::new(KeyCode::Down, KeyModifiers::NONE),
                KeyAction::ScrollDown,
                "Scroll down",
            ),
            KeyBinding::chat(
                KeyEvent::new(KeyCode::Up, KeyModifiers::NONE),
                KeyAction::ScrollUp,
                "Scroll up",
            ),
            // Jump to top/bottom
            KeyBinding::chat(
                KeyEvent::new(KeyCode::Char('g'), KeyModifiers::NONE),
                KeyAction::ScrollToTop,
                "Scroll to top",
            ),
            KeyBinding::chat(
                KeyEvent::new(KeyCode::Char('G'), KeyModifiers::SHIFT),
                KeyAction::ScrollToBottom,
                "Scroll to bottom",
            ),
            KeyBinding::chat(
                KeyEvent::new(KeyCode::Home, KeyModifiers::NONE),
                KeyAction::ScrollToTop,
                "Scroll to top",
            ),
            KeyBinding::chat(
                KeyEvent::new(KeyCode::End, KeyModifiers::NONE),
                KeyAction::ScrollToBottom,
                "Scroll to bottom",
            ),
            // Page up/down
            KeyBinding::chat(
                KeyEvent::new(KeyCode::PageUp, KeyModifiers::NONE),
                KeyAction::ScrollPageUp,
                "Page up",
            ),
            KeyBinding::chat(
                KeyEvent::new(KeyCode::PageDown, KeyModifiers::NONE),
                KeyAction::ScrollPageDown,
                "Page down",
            ),
            KeyBinding::chat(
                KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL),
                KeyAction::ScrollPageUp,
                "Half page up",
            ),
            KeyBinding::chat(
                KeyEvent::new(KeyCode::Char('d'), KeyModifiers::CONTROL),
                KeyAction::ScrollPageDown,
                "Half page down",
            ),
            // Copy (vim yank)
            KeyBinding::chat(
                KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE),
                KeyAction::Copy,
                "Copy selected (yank)",
            ),
            // Paste (vim style)
            KeyBinding::chat(
                KeyEvent::new(KeyCode::Char('p'), KeyModifiers::NONE),
                KeyAction::Paste,
                "Paste (vim)",
            ),
            // Cycle permission mode
            KeyBinding::chat(
                KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE),
                KeyAction::CyclePermissionMode,
                "Cycle permission mode",
            ),
            // Toggle tool details
            KeyBinding::chat(
                KeyEvent::new(KeyCode::Char('e'), KeyModifiers::NONE),
                KeyAction::ToggleToolDetails,
                "Toggle tool details",
            ),
        ]);

        // === Sidebar context bindings ===
        mapper.add_bindings(vec![
            // Load session
            KeyBinding::sidebar(
                KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE),
                KeyAction::LoadSession(Uuid::nil()),
                "Load selected session",
            ),
            // Delete session
            KeyBinding::sidebar(
                KeyEvent::new(KeyCode::Char('d'), KeyModifiers::NONE),
                KeyAction::DeleteSession,
                "Delete session",
            ),
            KeyBinding::sidebar(
                KeyEvent::new(KeyCode::Delete, KeyModifiers::NONE),
                KeyAction::DeleteSession,
                "Delete session",
            ),
            // Rename session
            KeyBinding::sidebar(
                KeyEvent::new(KeyCode::Char('r'), KeyModifiers::NONE),
                KeyAction::RenameSession,
                "Rename session",
            ),
            KeyBinding::sidebar(
                KeyEvent::new(KeyCode::F(2), KeyModifiers::NONE),
                KeyAction::RenameSession,
                "Rename session",
            ),
            // Export session
            KeyBinding::sidebar(
                KeyEvent::new(KeyCode::Char('e'), KeyModifiers::NONE),
                KeyAction::ExportSession,
                "Export session",
            ),
            // Navigation in sidebar
            KeyBinding::sidebar(
                KeyEvent::new(KeyCode::Char('j'), KeyModifiers::NONE),
                KeyAction::ScrollDown,
                "Move down",
            ),
            KeyBinding::sidebar(
                KeyEvent::new(KeyCode::Char('k'), KeyModifiers::NONE),
                KeyAction::ScrollUp,
                "Move up",
            ),
            KeyBinding::sidebar(
                KeyEvent::new(KeyCode::Down, KeyModifiers::NONE),
                KeyAction::ScrollDown,
                "Move down",
            ),
            KeyBinding::sidebar(
                KeyEvent::new(KeyCode::Up, KeyModifiers::NONE),
                KeyAction::ScrollUp,
                "Move up",
            ),
        ]);

        // === Approval context bindings ===
        mapper.add_bindings(vec![
            // Approve
            KeyBinding::approval(
                KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE),
                KeyAction::Approve,
                "Approve",
            ),
            KeyBinding::approval(
                KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE),
                KeyAction::Approve,
                "Approve",
            ),
            // Reject
            KeyBinding::approval(
                KeyEvent::new(KeyCode::Char('n'), KeyModifiers::NONE),
                KeyAction::Reject,
                "Reject",
            ),
            KeyBinding::approval(
                KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE),
                KeyAction::Reject,
                "Reject",
            ),
            // Approve for session (allow this tool for the session)
            KeyBinding::approval(
                KeyEvent::new(KeyCode::Char('s'), KeyModifiers::NONE),
                KeyAction::ApproveSession,
                "Approve for session",
            ),
            // Approve always (add to always-allowed list)
            KeyBinding::approval(
                KeyEvent::new(KeyCode::Char('a'), KeyModifiers::NONE),
                KeyAction::ApproveAlways,
                "Always allow",
            ),
            KeyBinding::approval(
                KeyEvent::new(KeyCode::Char('A'), KeyModifiers::SHIFT),
                KeyAction::ApproveAll,
                "Approve all",
            ),
            // Reject all
            KeyBinding::approval(
                KeyEvent::new(KeyCode::Char('r'), KeyModifiers::NONE),
                KeyAction::RejectAll,
                "Reject all",
            ),
            KeyBinding::approval(
                KeyEvent::new(KeyCode::Char('R'), KeyModifiers::SHIFT),
                KeyAction::RejectAll,
                "Reject all",
            ),
            // View diff
            KeyBinding::approval(
                KeyEvent::new(KeyCode::Char('d'), KeyModifiers::NONE),
                KeyAction::ViewDiff,
                "View diff",
            ),
        ]);

        // === Help context bindings ===
        mapper.add_bindings(vec![
            // Close help
            KeyBinding::help(
                KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE),
                KeyAction::Cancel,
                "Close help",
            ),
            KeyBinding::help(
                KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE),
                KeyAction::Cancel,
                "Close help",
            ),
            KeyBinding::help(
                KeyEvent::new(KeyCode::Char('?'), KeyModifiers::NONE),
                KeyAction::Cancel,
                "Close help",
            ),
            // Scroll in help
            KeyBinding::help(
                KeyEvent::new(KeyCode::Char('j'), KeyModifiers::NONE),
                KeyAction::ScrollDown,
                "Scroll down",
            ),
            KeyBinding::help(
                KeyEvent::new(KeyCode::Char('k'), KeyModifiers::NONE),
                KeyAction::ScrollUp,
                "Scroll up",
            ),
            KeyBinding::help(
                KeyEvent::new(KeyCode::Down, KeyModifiers::NONE),
                KeyAction::ScrollDown,
                "Scroll down",
            ),
            KeyBinding::help(
                KeyEvent::new(KeyCode::Up, KeyModifiers::NONE),
                KeyAction::ScrollUp,
                "Scroll up",
            ),
        ]);

        mapper
    }

    /// Add a single binding.
    pub fn add_binding(&mut self, binding: KeyBinding) {
        self.bindings.push(binding);
    }

    /// Add multiple bindings.
    pub fn add_bindings(&mut self, bindings: Vec<KeyBinding>) {
        self.bindings.extend(bindings);
    }

    /// Get the action for a key event in the given context.
    ///
    /// Context-specific bindings take precedence over global bindings.
    pub fn get_action(&self, key: KeyEvent, context: ActionContext) -> KeyAction {
        // First, look for context-specific binding
        if context != ActionContext::Global {
            for binding in &self.bindings {
                if binding.context == context && keys_match(&binding.key, &key) {
                    return binding.action.clone();
                }
            }
        }

        // Then, look for global binding
        for binding in &self.bindings {
            if binding.context == ActionContext::Global && keys_match(&binding.key, &key) {
                return binding.action.clone();
            }
        }

        KeyAction::None
    }

    /// Get all bindings for a specific context.
    pub fn bindings_for_context(&self, context: ActionContext) -> Vec<&KeyBinding> {
        self.bindings
            .iter()
            .filter(|b| b.context == context)
            .collect()
    }

    /// Get all unique bindings.
    pub fn all_bindings(&self) -> &[KeyBinding] {
        &self.bindings
    }

    /// Get bindings grouped by context for help display.
    pub fn bindings_by_context(&self) -> Vec<(ActionContext, Vec<&KeyBinding>)> {
        ActionContext::all()
            .iter()
            .map(|&ctx| (ctx, self.bindings_for_context(ctx)))
            .filter(|(_, bindings)| !bindings.is_empty())
            .collect()
    }
}

impl Default for ActionMapper {
    fn default() -> Self {
        Self::default_bindings()
    }
}

// ============================================================================
// Helper functions
// ============================================================================

/// Check if two key events match (ignoring key state).
fn keys_match(a: &KeyEvent, b: &KeyEvent) -> bool {
    a.code == b.code && a.modifiers == b.modifiers
}

/// Parse a key string like "Ctrl+C" into a KeyEvent.
///
/// Supported formats:
/// - Single character: "a", "1", "?"
/// - With modifiers: "Ctrl+C", "Shift+Enter", "Alt+X"
/// - Special keys: "Enter", "Esc", "Tab", "Space", "Backspace"
/// - Function keys: "F1", "F2", ..., "F12"
/// - Arrow keys: "Up", "Down", "Left", "Right"
/// - Page keys: "PageUp", "PageDown", "Home", "End"
pub fn parse_key_string(s: &str) -> Option<KeyEvent> {
    let parts: Vec<&str> = s.split('+').collect();
    let mut modifiers = KeyModifiers::NONE;
    let key_part;

    if parts.len() == 1 {
        key_part = parts[0];
    } else {
        // Parse modifiers
        for &part in &parts[..parts.len() - 1] {
            match part.to_lowercase().as_str() {
                "ctrl" | "control" => modifiers |= KeyModifiers::CONTROL,
                "alt" => modifiers |= KeyModifiers::ALT,
                "shift" => modifiers |= KeyModifiers::SHIFT,
                "super" | "meta" | "cmd" => modifiers |= KeyModifiers::SUPER,
                _ => return None,
            }
        }
        key_part = parts.last()?;
    }

    let code = parse_key_code(key_part)?;
    Some(KeyEvent::new(code, modifiers))
}

/// Parse a key code from a string.
fn parse_key_code(s: &str) -> Option<KeyCode> {
    // Check for function keys first
    if let Some(num) = s.strip_prefix('F').or_else(|| s.strip_prefix('f')) {
        if let Ok(n) = num.parse::<u8>() {
            if (1..=12).contains(&n) {
                return Some(KeyCode::F(n));
            }
        }
    }

    match s.to_lowercase().as_str() {
        // Special keys
        "enter" | "return" => Some(KeyCode::Enter),
        "esc" | "escape" => Some(KeyCode::Esc),
        "tab" => Some(KeyCode::Tab),
        "backtab" => Some(KeyCode::BackTab),
        "space" => Some(KeyCode::Char(' ')),
        "backspace" | "bs" => Some(KeyCode::Backspace),
        "delete" | "del" => Some(KeyCode::Delete),
        "insert" | "ins" => Some(KeyCode::Insert),

        // Arrow keys
        "up" => Some(KeyCode::Up),
        "down" => Some(KeyCode::Down),
        "left" => Some(KeyCode::Left),
        "right" => Some(KeyCode::Right),

        // Page keys
        "pageup" | "pgup" => Some(KeyCode::PageUp),
        "pagedown" | "pgdn" | "pgdown" => Some(KeyCode::PageDown),
        "home" => Some(KeyCode::Home),
        "end" => Some(KeyCode::End),

        // Single character
        _ if s.chars().count() == 1 => Some(KeyCode::Char(s.chars().next()?)),

        _ => None,
    }
}

/// Format a KeyEvent for display.
///
/// Returns a human-readable string representation of the key event.
pub fn format_key(key: &KeyEvent) -> String {
    let mut parts = Vec::new();

    if key.modifiers.contains(KeyModifiers::CONTROL) {
        parts.push("Ctrl");
    }
    if key.modifiers.contains(KeyModifiers::ALT) {
        parts.push("Alt");
    }
    if key.modifiers.contains(KeyModifiers::SHIFT) {
        parts.push("Shift");
    }
    if key.modifiers.contains(KeyModifiers::SUPER) {
        parts.push("Super");
    }

    let key_name = format_key_code(&key.code);
    parts.push(&key_name);

    parts.join("+")
}

/// Format a KeyCode for display.
fn format_key_code(code: &KeyCode) -> String {
    match code {
        KeyCode::Char(' ') => "Space".to_string(),
        KeyCode::Char(c) => {
            if c.is_uppercase() || !c.is_alphanumeric() {
                c.to_string()
            } else {
                c.to_uppercase().to_string()
            }
        }
        KeyCode::Enter => "Enter".to_string(),
        KeyCode::Esc => "Esc".to_string(),
        KeyCode::Tab => "Tab".to_string(),
        KeyCode::BackTab => "BackTab".to_string(),
        KeyCode::Backspace => "Backspace".to_string(),
        KeyCode::Delete => "Delete".to_string(),
        KeyCode::Insert => "Insert".to_string(),
        KeyCode::Up => "Up".to_string(),
        KeyCode::Down => "Down".to_string(),
        KeyCode::Left => "Left".to_string(),
        KeyCode::Right => "Right".to_string(),
        KeyCode::PageUp => "PageUp".to_string(),
        KeyCode::PageDown => "PageDown".to_string(),
        KeyCode::Home => "Home".to_string(),
        KeyCode::End => "End".to_string(),
        KeyCode::F(n) => format!("F{n}"),
        KeyCode::Null => "Null".to_string(),
        _ => format!("{code:?}"),
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_action_display_roundtrip() {
        let actions = vec![
            KeyAction::Quit,
            KeyAction::Help,
            KeyAction::FocusNext,
            KeyAction::ScrollUp,
            KeyAction::Submit,
            KeyAction::Copy,
            KeyAction::Approve,
            KeyAction::None,
        ];

        for action in actions {
            let s = action.to_string();
            let parsed: KeyAction = s.parse().unwrap();
            assert_eq!(action, parsed);
        }
    }

    #[test]
    fn test_action_with_uuid() {
        let id = Uuid::new_v4();
        let action = KeyAction::LoadSession(id);
        let s = action.to_string();
        let parsed: KeyAction = s.parse().unwrap();
        assert_eq!(action, parsed);
    }

    #[test]
    fn test_action_with_command() {
        let action = KeyAction::ExecuteSlashCommand("help".to_string());
        let s = action.to_string();
        let parsed: KeyAction = s.parse().unwrap();
        assert_eq!(action, parsed);
    }

    #[test]
    fn test_parse_key_string() {
        // Simple keys
        assert_eq!(
            parse_key_string("a"),
            Some(KeyEvent::new(KeyCode::Char('a'), KeyModifiers::NONE))
        );
        assert_eq!(
            parse_key_string("Enter"),
            Some(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE))
        );
        assert_eq!(
            parse_key_string("Esc"),
            Some(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE))
        );

        // With modifiers
        assert_eq!(
            parse_key_string("Ctrl+C"),
            Some(KeyEvent::new(KeyCode::Char('C'), KeyModifiers::CONTROL))
        );
        assert_eq!(
            parse_key_string("Shift+Enter"),
            Some(KeyEvent::new(KeyCode::Enter, KeyModifiers::SHIFT))
        );
        assert_eq!(
            parse_key_string("Ctrl+Shift+X"),
            Some(KeyEvent::new(
                KeyCode::Char('x'),
                KeyModifiers::CONTROL | KeyModifiers::SHIFT
            ))
        );

        // Function keys
        assert_eq!(
            parse_key_string("F1"),
            Some(KeyEvent::new(KeyCode::F(1), KeyModifiers::NONE))
        );
        assert_eq!(
            parse_key_string("Ctrl+F12"),
            Some(KeyEvent::new(KeyCode::F(12), KeyModifiers::CONTROL))
        );

        // Invalid
        assert_eq!(parse_key_string("InvalidKey"), None);
    }

    #[test]
    fn test_format_key() {
        assert_eq!(
            format_key(&KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL)),
            "Ctrl+C"
        );
        assert_eq!(
            format_key(&KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)),
            "Enter"
        );
        assert_eq!(
            format_key(&KeyEvent::new(KeyCode::F(1), KeyModifiers::NONE)),
            "F1"
        );
        assert_eq!(
            format_key(&KeyEvent::new(
                KeyCode::Char('x'),
                KeyModifiers::CONTROL | KeyModifiers::SHIFT
            )),
            "Ctrl+Shift+X"
        );
    }

    #[test]
    fn test_action_mapper_default() {
        let mapper = ActionMapper::default_bindings();

        // Test global bindings - Ctrl+C is Copy (not Quit)
        let copy_key = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
        assert_eq!(
            mapper.get_action(copy_key, ActionContext::Global),
            KeyAction::Copy
        );

        // Ctrl+Q is Quit
        let quit_key = KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL);
        assert_eq!(
            mapper.get_action(quit_key, ActionContext::Global),
            KeyAction::Quit
        );

        // Test context-specific bindings
        let submit_key = KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);
        assert_eq!(
            mapper.get_action(submit_key, ActionContext::Input),
            KeyAction::Submit
        );

        // Test global fallback
        let help_key = KeyEvent::new(KeyCode::Char('?'), KeyModifiers::NONE);
        assert_eq!(
            mapper.get_action(help_key, ActionContext::Chat),
            KeyAction::Help
        );
    }

    #[test]
    fn test_action_mapper_context_override() {
        let mapper = ActionMapper::default_bindings();

        // 'y' in chat context should be Copy
        let y_key = KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE);
        assert_eq!(
            mapper.get_action(y_key, ActionContext::Chat),
            KeyAction::Copy
        );

        // 'y' in approval context should be Approve
        assert_eq!(
            mapper.get_action(y_key, ActionContext::Approval),
            KeyAction::Approve
        );
    }

    #[test]
    fn test_bindings_for_context() {
        let mapper = ActionMapper::default_bindings();

        let global_bindings = mapper.bindings_for_context(ActionContext::Global);
        assert!(!global_bindings.is_empty());

        let input_bindings = mapper.bindings_for_context(ActionContext::Input);
        assert!(!input_bindings.is_empty());
    }

    #[test]
    fn test_action_requires_confirmation() {
        assert!(KeyAction::Quit.requires_confirmation());
        assert!(KeyAction::DeleteSession.requires_confirmation());
        assert!(!KeyAction::Help.requires_confirmation());
        assert!(!KeyAction::ScrollUp.requires_confirmation());
    }
}
