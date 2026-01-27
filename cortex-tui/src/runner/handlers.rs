//! Action handlers that connect KeyActions to application logic.
//!
//! This module provides the implementation for each KeyAction, separated from
//! the event loop for better organization and testability.
//!
//! ## Architecture
//!
//! ```text
//! KeyEvent -> ActionMapper -> KeyAction -> ActionHandler -> AppState mutation
//! ```
//!
//! The `ActionHandler` receives a `KeyAction` and executes the corresponding
//! logic against the application state, optionally interacting with the
//! session bridge for backend communication.
//!
//! ## Example
//!
//! ```rust,ignore
//! let mut handler = ActionHandler::new(&mut state, session.as_ref(), &mut stream);
//!
//! match handler.handle(KeyAction::Submit).await {
//!     Ok(true) => println!("Action consumed"),
//!     Ok(false) => println!("Action not handled"),
//!     Err(e) => eprintln!("Error: {}", e),
//! }
//! ```

use crate::actions::KeyAction;
use crate::app::{AppState, AppView, FocusTarget};
use crate::bridge::{SessionBridge, StreamController};

use cortex_core::widgets::Message;
use cortex_protocol::ReviewDecision;

use anyhow::Result;

// ============================================================================
// ACTION HANDLER
// ============================================================================

/// Handles KeyAction execution against application state.
///
/// This struct separates action handling logic from the event loop for better
/// testability and organization. It holds mutable references to the application
/// state and stream controller, and an optional reference to the session bridge
/// for backend communication.
///
/// # Lifetime
///
/// The handler borrows all its dependencies for the duration of action handling,
/// ensuring safe concurrent access patterns.
pub struct ActionHandler<'a> {
    /// Mutable reference to the application state
    state: &'a mut AppState,
    /// Optional reference to the session bridge for backend communication
    session: Option<&'a SessionBridge>,
    /// Mutable reference to the stream controller for streaming state
    stream: &'a mut StreamController,
}

impl<'a> ActionHandler<'a> {
    /// Creates a new action handler with the given dependencies.
    ///
    /// # Arguments
    ///
    /// * `state` - Mutable reference to the application state
    /// * `session` - Optional reference to the session bridge
    /// * `stream` - Mutable reference to the stream controller
    pub fn new(
        state: &'a mut AppState,
        session: Option<&'a SessionBridge>,
        stream: &'a mut StreamController,
    ) -> Self {
        Self {
            state,
            session,
            stream,
        }
    }
}

// ============================================================================
// MAIN DISPATCH
// ============================================================================

impl<'a> ActionHandler<'a> {
    /// Handle a key action, returning whether it was consumed.
    ///
    /// This is the main entry point for action handling. It dispatches the
    /// action to the appropriate handler method based on the action type.
    ///
    /// # Arguments
    ///
    /// * `action` - The key action to handle
    ///
    /// # Returns
    ///
    /// * `Ok(true)` - The action was handled and consumed
    /// * `Ok(false)` - The action was not handled (should propagate)
    /// * `Err(_)` - An error occurred during handling
    pub async fn handle(&mut self, action: KeyAction) -> Result<bool> {
        match action {
            // Core actions
            KeyAction::Quit => self.handle_quit().await,
            KeyAction::Help => self.handle_help(),
            KeyAction::Cancel => self.handle_cancel().await,

            // Navigation
            KeyAction::FocusNext => self.handle_focus_next(),
            KeyAction::FocusPrev => self.handle_focus_prev(),
            KeyAction::FocusInput => self.handle_focus(FocusTarget::Input),
            KeyAction::FocusChat => self.handle_focus(FocusTarget::Chat),
            KeyAction::FocusSidebar => self.handle_focus(FocusTarget::Sidebar),

            // Scrolling
            KeyAction::ScrollUp => self.handle_scroll(-1),
            KeyAction::ScrollDown => self.handle_scroll(1),
            KeyAction::ScrollPageUp => {
                // Use terminal height - 1 for standard page scroll (provides context overlap)
                let page_size = (self.state.terminal_size.1 as i32).saturating_sub(1).max(1);
                self.handle_scroll(-page_size)
            }
            KeyAction::ScrollPageDown => {
                // Use terminal height - 1 for standard page scroll (provides context overlap)
                let page_size = (self.state.terminal_size.1 as i32).saturating_sub(1).max(1);
                self.handle_scroll(page_size)
            }
            KeyAction::ScrollToTop => self.handle_scroll_to_top(),
            KeyAction::ScrollToBottom => self.handle_scroll_to_bottom(),

            // Input
            KeyAction::Submit => self.handle_submit().await,
            KeyAction::NewLine => self.handle_newline(),
            KeyAction::Clear => self.handle_clear(),
            KeyAction::HistoryPrev => self.handle_history_prev(),
            KeyAction::HistoryNext => self.handle_history_next(),

            // View
            KeyAction::ToggleSidebar => self.handle_toggle_sidebar(),
            KeyAction::ToggleHelp => self.handle_help(),
            KeyAction::ToggleSettings => self.handle_settings(),
            KeyAction::CyclePermissionMode => self.handle_cycle_permission_mode(),
            KeyAction::ToggleToolDetails => self.handle_toggle_tool_details(),

            // Session
            KeyAction::NewSession => self.handle_new_session().await,
            KeyAction::DeleteSession => self.handle_delete_session().await,
            KeyAction::RenameSession => self.handle_rename_session(),
            KeyAction::ExportSession => self.handle_export_session().await,

            // Model
            KeyAction::SwitchModel => self.handle_switch_model(),
            // SwitchProvider removed: provider is now always "cortex"

            // Edit
            KeyAction::Copy => self.handle_copy(),
            KeyAction::Paste => self.handle_paste(),
            KeyAction::SelectAll => self.handle_select_all(),

            // Approval
            KeyAction::Approve => self.handle_approve().await,
            KeyAction::Reject => self.handle_reject().await,
            KeyAction::ApproveSession => self.handle_approve_session().await,
            KeyAction::ApproveAlways => self.handle_approve_always().await,
            KeyAction::ApproveAll => self.handle_approve_all().await,
            KeyAction::RejectAll => self.handle_reject_all().await,
            KeyAction::ViewDiff => self.handle_view_diff(),

            // Tools
            KeyAction::CancelTool => self.handle_cancel_tool().await,
            KeyAction::RetryTool => self.handle_retry_tool().await,

            // Operation Mode
            KeyAction::ToggleOperationMode => self.handle_toggle_operation_mode(),
            KeyAction::ApproveSpec => self.handle_approve_spec().await,
            KeyAction::RejectSpec => self.handle_reject_spec(),

            // Context
            KeyAction::AddFile => self.handle_add_file(),
            KeyAction::AddFolder => self.handle_add_folder(),
            KeyAction::ClearContext => self.handle_clear_context(),

            // Commands
            KeyAction::ExecuteSlashCommand(cmd) => self.handle_slash_command(&cmd).await,

            // Session loading (has UUID parameter)
            KeyAction::LoadSession(id) => self.handle_load_session(id).await,

            // Card shortcuts (handled in event_loop.rs, not here)
            // These are handled by the EventLoop directly before ActionHandler
            KeyAction::OpenCommandPalette => Ok(false),
            KeyAction::OpenSessions => Ok(false),
            KeyAction::OpenMcp => Ok(false),

            // Transcript (handled in event_loop.rs)
            KeyAction::ViewTranscript => Ok(false),

            // Backtracking actions (handled in event_loop.rs for state coordination)
            KeyAction::OpenBacktrack => Ok(false),
            KeyAction::ConfirmBacktrack => Ok(false),
            KeyAction::CancelBacktrack => Ok(false),
            KeyAction::BacktrackPrev => Ok(false),
            KeyAction::BacktrackNext => Ok(false),
            KeyAction::ForkSession => Ok(false),

            // External editor (handled in event_loop.rs)
            KeyAction::OpenExternalEditor => Ok(false),

            // No action
            KeyAction::None => Ok(false),
        }
    }
}

// ============================================================================
// CORE ACTION HANDLERS
// ============================================================================

impl<'a> ActionHandler<'a> {
    /// Handle quit action - shutdown session and exit application.
    async fn handle_quit(&mut self) -> Result<bool> {
        // If streaming, interrupt first
        if self.state.streaming.is_streaming {
            self.handle_cancel().await?;
        }

        // Shutdown session if active
        if let Some(session) = self.session {
            if let Err(e) = session.shutdown().await {
                tracing::warn!("Error during session shutdown: {}", e);
            }
        }

        self.state.running = false;
        Ok(true)
    }

    /// Handle help action - show help view.
    fn handle_help(&mut self) -> Result<bool> {
        self.state.set_view(AppView::Help);
        Ok(true)
    }

    /// Handle cancel action - context-dependent cancellation.
    ///
    /// Behavior depends on current state:
    /// - If pending approval: reject it
    /// - If streaming: interrupt the stream
    /// - If in modal view: go back to previous view
    async fn handle_cancel(&mut self) -> Result<bool> {
        // Cancel depends on current state
        if self.state.pending_approval.is_some() {
            self.handle_reject().await?;
        } else if self.state.streaming.is_streaming {
            if let Some(session) = self.session {
                if let Err(e) = session.interrupt().await {
                    tracing::warn!("Error interrupting session: {}", e);
                }
            }
            self.stream.interrupt();
            self.state.stop_streaming();
        } else if self.state.view != AppView::Session {
            self.state.go_back();
        }
        Ok(true)
    }
}

// ============================================================================
// FOCUS HANDLERS
// ============================================================================

impl<'a> ActionHandler<'a> {
    /// Handle focus next action - cycle focus to next element.
    fn handle_focus_next(&mut self) -> Result<bool> {
        self.state.focus_next();
        Ok(true)
    }

    /// Handle focus previous action - cycle focus to previous element.
    fn handle_focus_prev(&mut self) -> Result<bool> {
        self.state.focus_prev();
        Ok(true)
    }

    /// Handle direct focus action - set focus to specific target.
    fn handle_focus(&mut self, target: FocusTarget) -> Result<bool> {
        self.state.set_focus(target);
        Ok(true)
    }
}

// ============================================================================
// SCROLL HANDLERS
// ============================================================================

impl<'a> ActionHandler<'a> {
    /// Handle scroll action - scroll focused component by delta.
    ///
    /// Positive delta scrolls down, negative scrolls up.
    fn handle_scroll(&mut self, delta: i32) -> Result<bool> {
        match self.state.focus {
            FocusTarget::Chat => self.state.scroll_chat(delta),
            FocusTarget::Sidebar => self.state.scroll_sidebar(delta),
            _ => {}
        }
        Ok(true)
    }

    /// Handle scroll to top action.
    fn handle_scroll_to_top(&mut self) -> Result<bool> {
        self.state.scroll_chat_to_top();
        Ok(true)
    }

    /// Handle scroll to bottom action.
    fn handle_scroll_to_bottom(&mut self) -> Result<bool> {
        self.state.scroll_chat_to_bottom();
        Ok(true)
    }
}

// ============================================================================
// INPUT HANDLERS
// ============================================================================

impl<'a> ActionHandler<'a> {
    /// Handle submit action - send user message to backend.
    ///
    /// This method:
    /// 1. Gets the text from the input widget
    /// 2. Checks for slash commands
    /// 3. Adds a user message to the conversation
    /// 4. Sends the message to the backend
    /// 5. Starts streaming state
    async fn handle_submit(&mut self) -> Result<bool> {
        let text = self.state.input.submit();
        if text.is_empty() {
            return Ok(false);
        }

        // Check for slash commands
        if text.starts_with('/') {
            return self.handle_slash_command(&text).await;
        }

        // Add user message
        let message = Message::user(&text);
        self.state.add_message(message);

        // Send to backend
        if let Some(session) = self.session {
            session.send_message(text).await?;
            self.state.start_streaming(None);
            self.stream.start_processing();
        }

        // Ensure we're in session view when sending messages
        if self.state.view == AppView::Session && self.state.messages.is_empty() {
            self.state.set_view(AppView::Session);
        }

        Ok(true)
    }

    /// Handle newline action - insert newline in multiline input.
    ///
    /// In multiline mode, this inserts a newline character.
    /// For single-line mode, this does nothing (submit handles Enter).
    fn handle_newline(&mut self) -> Result<bool> {
        // In multiline mode, insert newline
        // Otherwise, do nothing (submit handles single-line enter)
        // TODO: Check if input is in multiline mode and insert newline
        Ok(false)
    }

    /// Handle clear action - clear the input field.
    fn handle_clear(&mut self) -> Result<bool> {
        self.state.input.clear();
        Ok(true)
    }

    /// Handle history previous action - navigate to previous input.
    fn handle_history_prev(&mut self) -> Result<bool> {
        self.state.input.history_prev();
        Ok(true)
    }

    /// Handle history next action - navigate to next input.
    fn handle_history_next(&mut self) -> Result<bool> {
        self.state.input.history_next();
        Ok(true)
    }
}

// ============================================================================
// APPROVAL HANDLERS
// ============================================================================

impl<'a> ActionHandler<'a> {
    /// Handle approve action - approve pending tool execution.
    async fn handle_approve(&mut self) -> Result<bool> {
        if let Some(ref approval) = self.state.pending_approval {
            if let Some(session) = self.session {
                let call_id = serde_json::from_str::<serde_json::Value>(&approval.tool_args)
                    .ok()
                    .and_then(|v| {
                        v.get("call_id")
                            .and_then(|id| id.as_str())
                            .map(String::from)
                    })
                    .unwrap_or_default();
                session
                    .send_approval(call_id, ReviewDecision::Approved)
                    .await?;
            }
            self.state.approve();
            self.stream.start_streaming(); // Resume streaming after approval
        }
        Ok(true)
    }

    /// Handle reject action - reject pending tool execution.
    async fn handle_reject(&mut self) -> Result<bool> {
        if let Some(ref approval) = self.state.pending_approval {
            if let Some(session) = self.session {
                let call_id = serde_json::from_str::<serde_json::Value>(&approval.tool_args)
                    .ok()
                    .and_then(|v| {
                        v.get("call_id")
                            .and_then(|id| id.as_str())
                            .map(String::from)
                    })
                    .unwrap_or_default();
                session
                    .send_approval(call_id, ReviewDecision::Denied)
                    .await?;
            }
            self.state.reject();
        }
        Ok(true)
    }

    /// Handle approve session action - approve and auto-approve this tool for the session.
    /// Note: Tool execution is handled in event_loop.rs for the new provider system.
    async fn handle_approve_session(&mut self) -> Result<bool> {
        if let Some(ref approval) = self.state.pending_approval {
            if let Some(session) = self.session {
                let call_id = serde_json::from_str::<serde_json::Value>(&approval.tool_args)
                    .ok()
                    .and_then(|v| {
                        v.get("call_id")
                            .and_then(|id| id.as_str())
                            .map(String::from)
                    })
                    .unwrap_or_default();
                session
                    .send_approval(call_id, ReviewDecision::ApprovedForSession)
                    .await?;
            }
            self.state.approve();
            self.stream.start_streaming();
        }
        Ok(true)
    }

    /// Handle approve always action - approve and add to always-allowed list.
    /// Note: Tool execution is handled in event_loop.rs for the new provider system.
    async fn handle_approve_always(&mut self) -> Result<bool> {
        if let Some(ref approval) = self.state.pending_approval {
            if let Some(session) = self.session {
                let call_id = serde_json::from_str::<serde_json::Value>(&approval.tool_args)
                    .ok()
                    .and_then(|v| {
                        v.get("call_id")
                            .and_then(|id| id.as_str())
                            .map(String::from)
                    })
                    .unwrap_or_default();
                // For legacy session, treat as approved for session
                session
                    .send_approval(call_id, ReviewDecision::ApprovedForSession)
                    .await?;
            }
            self.state.approve();
            self.stream.start_streaming();
        }
        Ok(true)
    }

    /// Handle approve all action - approve for entire session.
    async fn handle_approve_all(&mut self) -> Result<bool> {
        if let Some(ref approval) = self.state.pending_approval {
            if let Some(session) = self.session {
                let call_id = serde_json::from_str::<serde_json::Value>(&approval.tool_args)
                    .ok()
                    .and_then(|v| {
                        v.get("call_id")
                            .and_then(|id| id.as_str())
                            .map(String::from)
                    })
                    .unwrap_or_default();
                session
                    .send_approval(call_id, ReviewDecision::ApprovedForSession)
                    .await?;
            }
            self.state.approve();
            self.stream.start_streaming(); // Resume streaming
        }
        Ok(true)
    }

    /// Handle reject all action - abort the current turn.
    async fn handle_reject_all(&mut self) -> Result<bool> {
        if let Some(ref approval) = self.state.pending_approval {
            if let Some(session) = self.session {
                let call_id = serde_json::from_str::<serde_json::Value>(&approval.tool_args)
                    .ok()
                    .and_then(|v| {
                        v.get("call_id")
                            .and_then(|id| id.as_str())
                            .map(String::from)
                    })
                    .unwrap_or_default();
                session
                    .send_approval(call_id, ReviewDecision::Abort)
                    .await?;
            }
            self.state.reject();
        }
        Ok(true)
    }

    /// Handle view diff action - toggle diff view in approval modal.
    fn handle_view_diff(&mut self) -> Result<bool> {
        // Toggle diff view in approval modal
        // TODO: Implement diff view toggle in ApprovalState
        tracing::debug!("View diff requested");
        Ok(true)
    }
}

// ============================================================================
// SESSION HANDLERS
// ============================================================================

impl<'a> ActionHandler<'a> {
    /// Handle new session action - create a new session.
    async fn handle_new_session(&mut self) -> Result<bool> {
        // TODO: Create new session via session bridge
        tracing::info!("New session requested");
        self.state.new_session();
        Ok(true)
    }

    /// Handle load session action - load an existing session by ID.
    async fn handle_load_session(&mut self, id: uuid::Uuid) -> Result<bool> {
        // TODO: Load session from storage via session bridge
        tracing::info!("Load session requested: {}", id);
        self.state.load_session(id);
        Ok(true)
    }

    /// Handle delete session action - delete the selected session.
    async fn handle_delete_session(&mut self) -> Result<bool> {
        // TODO: Delete selected session from storage
        tracing::info!("Delete session requested");
        Ok(true)
    }

    /// Handle rename session action - show rename dialog.
    fn handle_rename_session(&mut self) -> Result<bool> {
        // TODO: Show rename dialog
        tracing::info!("Rename session requested");
        Ok(true)
    }

    /// Handle export session action - export session to file.
    async fn handle_export_session(&mut self) -> Result<bool> {
        // TODO: Export session to file
        tracing::info!("Export session requested");
        Ok(true)
    }
}

// ============================================================================
// VIEW HANDLERS
// ============================================================================

impl<'a> ActionHandler<'a> {
    /// Handle toggle sidebar action.
    fn handle_toggle_sidebar(&mut self) -> Result<bool> {
        self.state.toggle_sidebar();
        Ok(true)
    }

    /// Handle settings action - show settings view.
    fn handle_settings(&mut self) -> Result<bool> {
        self.state.set_view(AppView::Settings);
        Ok(true)
    }

    /// Handle cycle permission mode action - cycle through permission modes.
    fn handle_cycle_permission_mode(&mut self) -> Result<bool> {
        self.state.cycle_permission_mode();
        Ok(true)
    }

    /// Handle toggle tool details action - toggle tool details visibility.
    fn handle_toggle_tool_details(&mut self) -> Result<bool> {
        // TODO: Implement proper tool details toggling
        tracing::debug!("Toggle tool details requested");
        Ok(true)
    }
}

// ============================================================================
// MODEL HANDLERS
// ============================================================================

impl<'a> ActionHandler<'a> {
    /// Handle switch model action - show model picker.
    fn handle_switch_model(&mut self) -> Result<bool> {
        // TODO: Show model picker dialog
        tracing::info!("Switch model requested");
        Ok(true)
    }

    // handle_switch_provider removed: provider is now always "cortex"
}

// ============================================================================
// EDIT HANDLERS
// ============================================================================

impl<'a> ActionHandler<'a> {
    /// Handle copy action - copy selection to clipboard.
    ///
    /// If text is selected in the chat area, copies it to clipboard.
    /// This is triggered by Ctrl+Shift+C or right-click.
    fn handle_copy(&mut self) -> Result<bool> {
        // Check if we have a text selection
        if self.state.text_selection.has_selection() {
            // The actual copy is done in event_loop via copy_selection_to_clipboard
            // Here we just signal that copy was requested
            tracing::debug!("Copy from selection requested");
            // Note: The actual clipboard copy happens in event_loop because
            // we need access to the terminal buffer which isn't available here.
            // We return true to indicate the action was handled.
            return Ok(true);
        }

        // If focus is on input, copy from input field
        if self.state.focus == FocusTarget::Input {
            // tui-textarea handles its own copy with Ctrl+C
            // For Ctrl+Shift+C, we let it pass through
            tracing::debug!("Copy from input requested");
        }

        Ok(true)
    }

    /// Handle paste action - paste from clipboard.
    ///
    /// Pastes clipboard content into the input field.
    fn handle_paste(&mut self) -> Result<bool> {
        // Only paste when input is focused
        if self.state.focus == FocusTarget::Input {
            match arboard::Clipboard::new() {
                Ok(mut clipboard) => {
                    if let Ok(text) = clipboard.get_text() {
                        // Insert text into input
                        self.state.input.insert_str(&text);
                        tracing::debug!("Pasted {} chars from clipboard", text.len());
                    }
                }
                Err(e) => {
                    tracing::warn!("Clipboard unavailable: {}", e);
                }
            }
        }
        Ok(true)
    }

    /// Handle select all action - select all in input.
    fn handle_select_all(&mut self) -> Result<bool> {
        if self.state.focus == FocusTarget::Input {
            self.state.input.select_all();
            tracing::debug!("Selected all text in input");
        }
        Ok(true)
    }
}

// ============================================================================
// TOOL HANDLERS
// ============================================================================

impl<'a> ActionHandler<'a> {
    /// Handle cancel tool action - cancel current tool execution.
    async fn handle_cancel_tool(&mut self) -> Result<bool> {
        if let Some(session) = self.session {
            session.interrupt().await?;
        }
        self.stream.interrupt();
        Ok(true)
    }

    /// Handle retry tool action - retry last failed tool.
    async fn handle_retry_tool(&mut self) -> Result<bool> {
        // TODO: Retry last failed tool execution
        tracing::info!("Retry tool requested");
        Ok(true)
    }
}

// ============================================================================
// OPERATION MODE HANDLERS
// ============================================================================

impl<'a> ActionHandler<'a> {
    /// Handle toggle operation mode action - cycle Build -> Plan -> Spec -> Build.
    ///
    /// This changes the agent's operation mode:
    /// - Build: Full access, can modify files and execute commands
    /// - Plan: Read-only, describes changes without applying them
    /// - Spec: Generates a detailed plan for approval before building
    fn handle_toggle_operation_mode(&mut self) -> Result<bool> {
        let old_mode = self.state.get_operation_mode();
        self.state.toggle_operation_mode();
        let new_mode = self.state.get_operation_mode();

        tracing::info!(
            "Operation mode changed: {} ({}) -> {} ({})",
            old_mode.name(),
            old_mode.indicator(),
            new_mode.name(),
            new_mode.indicator()
        );

        // Show toast notification for mode change
        self.state.toasts.info(format!(
            "Mode: {} {}",
            new_mode.indicator(),
            new_mode.name()
        ));

        Ok(true)
    }

    /// Handle approve spec action - approve a spec plan and transition to build mode.
    async fn handle_approve_spec(&mut self) -> Result<bool> {
        if !self.state.is_spec_mode() {
            tracing::debug!("Approve spec called but not in spec mode");
            return Ok(false);
        }

        // TODO: Implement spec plan approval flow
        // This will involve:
        // 1. Getting the pending spec plan from the approval manager
        // 2. Transitioning to Build mode
        // 3. Applying the approved plan

        tracing::info!("Spec plan approved - transitioning to Build mode");
        self.state
            .set_operation_mode(crate::app::OperationMode::Build);
        self.state
            .toasts
            .success("Plan approved - now in Build mode");

        Ok(true)
    }

    /// Handle reject spec action - reject the spec plan and stay in spec mode.
    fn handle_reject_spec(&mut self) -> Result<bool> {
        if !self.state.is_spec_mode() {
            tracing::debug!("Reject spec called but not in spec mode");
            return Ok(false);
        }

        // TODO: Implement spec plan rejection flow
        tracing::info!("Spec plan rejected");
        self.state
            .toasts
            .warning("Plan rejected - staying in Spec mode");

        Ok(true)
    }
}

// ============================================================================
// CONTEXT HANDLERS
// ============================================================================

impl<'a> ActionHandler<'a> {
    /// Handle add file action - show file picker.
    fn handle_add_file(&mut self) -> Result<bool> {
        // TODO: Show file picker dialog
        tracing::info!("Add file requested");
        Ok(true)
    }

    /// Handle add folder action - show folder picker.
    fn handle_add_folder(&mut self) -> Result<bool> {
        // TODO: Show folder picker dialog
        tracing::info!("Add folder requested");
        Ok(true)
    }

    /// Handle clear context action - clear all context files.
    fn handle_clear_context(&mut self) -> Result<bool> {
        // TODO: Clear context files
        tracing::info!("Clear context requested");
        Ok(true)
    }
}

// ============================================================================
// COMMAND HANDLERS
// ============================================================================

impl<'a> ActionHandler<'a> {
    /// Handle slash command - parse and execute a slash command.
    ///
    /// Supported commands:
    /// - `/help` - Show help
    /// - `/clear` - Clear messages
    /// - `/model <name>` - Switch model
    /// - `/quit` - Quit application
    async fn handle_slash_command(&mut self, cmd: &str) -> Result<bool> {
        tracing::debug!("Slash command: {}", cmd);

        let cmd = cmd.trim();
        let parts: Vec<&str> = cmd.splitn(2, ' ').collect();
        let command = parts
            .first()
            .map(|s| s.trim_start_matches('/'))
            .unwrap_or("");

        match command {
            "help" | "h" | "?" => {
                self.state.set_view(AppView::Help);
            }
            "clear" => {
                self.state.clear_messages();
            }
            "model" | "m" => {
                if let Some(model_name) = parts.get(1) {
                    if let Some(session) = self.session {
                        session.switch_model(model_name.to_string()).await?;
                        self.state.model = model_name.to_string();
                    }
                } else {
                    // Show model picker
                    self.handle_switch_model()?;
                }
            }
            "quit" | "q" | "exit" => {
                return self.handle_quit().await;
            }
            "new" | "n" => {
                return self.handle_new_session().await;
            }
            "compact" => {
                if let Some(session) = self.session {
                    session.compact().await?;
                }
            }
            "undo" | "u" => {
                if let Some(session) = self.session {
                    session.undo().await?;
                }
            }
            "redo" | "r" => {
                if let Some(session) = self.session {
                    session.redo().await?;
                }
            }
            _ => {
                tracing::warn!("Unknown command: {}", command);
                // Could show an error message to the user
            }
        }

        Ok(true)
    }
}

// ============================================================================
// TESTS
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::AppState;
    use crate::bridge::StreamController;

    fn create_test_state() -> AppState {
        AppState::new()
    }

    fn create_test_stream() -> StreamController {
        StreamController::new()
    }

    /// Helper to run an action and get the result without borrow conflicts.
    async fn run_action(
        state: &mut AppState,
        stream: &mut StreamController,
        action: KeyAction,
    ) -> Result<bool> {
        let mut handler = ActionHandler::new(state, None, stream);
        handler.handle(action).await
    }

    #[tokio::test]
    async fn test_handle_help() {
        let mut state = create_test_state();
        let mut stream = create_test_stream();

        let result = run_action(&mut state, &mut stream, KeyAction::Help).await;
        assert!(result.is_ok());
        assert!(result.unwrap());
        assert_eq!(state.view, AppView::Help);
    }

    #[tokio::test]
    async fn test_handle_focus_next() {
        let mut state = create_test_state();
        let mut stream = create_test_stream();

        assert_eq!(state.focus, FocusTarget::Input);

        let result = run_action(&mut state, &mut stream, KeyAction::FocusNext).await;
        assert!(result.is_ok());
        assert!(result.unwrap());
        assert_eq!(state.focus, FocusTarget::Chat);
    }

    #[tokio::test]
    async fn test_handle_focus_prev() {
        let mut state = create_test_state();
        let mut stream = create_test_stream();

        assert_eq!(state.focus, FocusTarget::Input);

        let result = run_action(&mut state, &mut stream, KeyAction::FocusPrev).await;
        assert!(result.is_ok());
        assert!(result.unwrap());
        assert_eq!(state.focus, FocusTarget::Sidebar);
    }

    #[tokio::test]
    async fn test_handle_focus_specific() {
        let mut state = create_test_state();
        let mut stream = create_test_stream();

        let result = run_action(&mut state, &mut stream, KeyAction::FocusChat).await;
        assert!(result.is_ok());
        assert!(result.unwrap());
        assert_eq!(state.focus, FocusTarget::Chat);
    }

    #[tokio::test]
    async fn test_handle_scroll() {
        let mut state = create_test_state();
        let mut stream = create_test_stream();
        state.set_focus(FocusTarget::Chat);

        let result = run_action(&mut state, &mut stream, KeyAction::ScrollDown).await;
        assert!(result.is_ok());
        assert!(result.unwrap());
        assert_eq!(state.chat_scroll, 1);

        let result = run_action(&mut state, &mut stream, KeyAction::ScrollUp).await;
        assert!(result.is_ok());
        assert_eq!(state.chat_scroll, 0);
    }

    #[tokio::test]
    async fn test_handle_toggle_sidebar() {
        let mut state = create_test_state();
        let mut stream = create_test_stream();

        assert!(state.sidebar_visible);

        let result = run_action(&mut state, &mut stream, KeyAction::ToggleSidebar).await;
        assert!(result.is_ok());
        assert!(result.unwrap());
        assert!(!state.sidebar_visible);
    }

    #[tokio::test]
    async fn test_handle_settings() {
        let mut state = create_test_state();
        let mut stream = create_test_stream();

        let result = run_action(&mut state, &mut stream, KeyAction::ToggleSettings).await;
        assert!(result.is_ok());
        assert!(result.unwrap());
        assert_eq!(state.view, AppView::Settings);
    }

    #[tokio::test]
    async fn test_handle_clear() {
        let mut state = create_test_state();
        let mut stream = create_test_stream();

        // Add some text to input
        state.input.set_text("test input");

        let result = run_action(&mut state, &mut stream, KeyAction::Clear).await;
        assert!(result.is_ok());
        assert!(result.unwrap());
        assert!(state.input.text().is_empty());
    }

    #[tokio::test]
    async fn test_handle_quit() {
        let mut state = create_test_state();
        let mut stream = create_test_stream();

        assert!(state.running);

        let result = run_action(&mut state, &mut stream, KeyAction::Quit).await;
        assert!(result.is_ok());
        assert!(result.unwrap());
        assert!(!state.running);
    }

    #[tokio::test]
    async fn test_handle_none() {
        let mut state = create_test_state();
        let mut stream = create_test_stream();

        let result = run_action(&mut state, &mut stream, KeyAction::None).await;
        assert!(result.is_ok());
        assert!(!result.unwrap()); // None action should not be consumed
    }

    #[tokio::test]
    async fn test_handle_submit_empty() {
        let mut state = create_test_state();
        let mut stream = create_test_stream();

        // Empty submit should return false
        let result = run_action(&mut state, &mut stream, KeyAction::Submit).await;
        assert!(result.is_ok());
        assert!(!result.unwrap());
    }

    #[tokio::test]
    async fn test_handle_new_session() {
        let mut state = create_test_state();
        let mut stream = create_test_stream();

        let result = run_action(&mut state, &mut stream, KeyAction::NewSession).await;
        assert!(result.is_ok());
        assert!(result.unwrap());
        assert!(state.session_id.is_some());
        assert_eq!(state.view, AppView::Session);
    }

    #[tokio::test]
    async fn test_handle_cancel_in_modal() {
        let mut state = create_test_state();
        let mut stream = create_test_stream();
        state.set_view(AppView::Help);

        let result = run_action(&mut state, &mut stream, KeyAction::Cancel).await;
        assert!(result.is_ok());
        assert!(result.unwrap());
        assert_eq!(state.view, AppView::Session);
    }

    #[tokio::test]
    async fn test_handle_scroll_page() {
        let mut state = create_test_state();
        let mut stream = create_test_stream();
        state.set_focus(FocusTarget::Chat);

        // Default terminal size is (80, 24), so page size = 24 - 1 = 23
        let expected_page_size = (state.terminal_size.1 as usize).saturating_sub(1).max(1);

        let result = run_action(&mut state, &mut stream, KeyAction::ScrollPageDown).await;
        assert!(result.is_ok());
        assert!(result.unwrap());
        assert_eq!(state.chat_scroll, expected_page_size);
    }
}
