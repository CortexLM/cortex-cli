//! MCP Server Manager Modal
//!
//! A comprehensive modal for managing MCP (Model Context Protocol) servers.
//! Supports listing, adding, removing, restarting, and authenticating servers.

use super::{CancelBehavior, Modal, ModalAction, ModalResult, render_search_bar};
use crate::widgets::action_bar::ActionBar;
use crate::widgets::selection_list::{SelectionItem, SelectionList, SelectionResult};
use cortex_core::style::{
    BORDER, CYAN_PRIMARY, ERROR, SUCCESS, SURFACE_1, TEXT, TEXT_DIM, TEXT_MUTED, WARNING,
};
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    widgets::{Block, Borders, Clear, Widget},
};

// ============================================================================
// MCP SERVER INFO
// ============================================================================

/// Status of an MCP server
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McpStatus {
    Running,
    Stopped,
    Starting,
    Error,
}

impl McpStatus {
    pub fn icon(&self) -> &'static str {
        match self {
            McpStatus::Running => "[*]",
            McpStatus::Stopped => "[ ]",
            McpStatus::Starting => "[~]",
            McpStatus::Error => "[!]",
        }
    }

    pub fn color(&self) -> ratatui::style::Color {
        match self {
            McpStatus::Running => SUCCESS,
            McpStatus::Stopped => TEXT_DIM,
            McpStatus::Starting => WARNING,
            McpStatus::Error => ERROR,
        }
    }

    pub fn text(&self) -> &'static str {
        match self {
            McpStatus::Running => "Running",
            McpStatus::Stopped => "Stopped",
            McpStatus::Starting => "Starting",
            McpStatus::Error => "Error",
        }
    }
}

/// Information about an MCP server for display
#[derive(Debug, Clone)]
pub struct McpServerInfo {
    pub name: String,
    pub status: McpStatus,
    pub tool_count: usize,
    pub error: Option<String>,
    pub requires_auth: bool,
}

// ============================================================================
// MCP MANAGER MODAL
// ============================================================================

/// Mode/state of the MCP Manager
#[derive(Debug, Clone)]
enum McpMode {
    /// Main list view
    List,
    /// Adding a new server
    AddServer {
        name: String,
        command: String,
        args: String,
        focus: AddServerFocus,
    },
    /// Confirming deletion
    ConfirmDelete { server_name: String },
    /// Setting API key
    SetAuth {
        server_name: String,
        api_key: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AddServerFocus {
    Name,
    Command,
    Args,
}

/// MCP Server Manager Modal
pub struct McpManagerModal {
    servers: Vec<McpServerInfo>,
    list: SelectionList,
    mode: McpMode,
}

impl McpManagerModal {
    /// Create a new MCP Manager modal with the given servers
    pub fn new(servers: Vec<McpServerInfo>) -> Self {
        let items: Vec<SelectionItem> = servers
            .iter()
            .map(|s| {
                let mut item = SelectionItem::new(&s.name).with_description(format!(
                    "{} - {} tools",
                    s.status.text(),
                    s.tool_count
                ));

                if s.requires_auth {
                    item = item.with_disabled(true, Some("Auth required".to_string()));
                }
                if s.status == McpStatus::Error {
                    if let Some(ref err) = s.error {
                        item = item.with_description(err.clone());
                    }
                }
                item
            })
            .collect();

        Self {
            servers,
            list: SelectionList::new(items).with_searchable(true),
            mode: McpMode::List,
        }
    }

    /// Get the currently selected server
    fn selected_server(&self) -> Option<&McpServerInfo> {
        self.list
            .selected_index()
            .and_then(|idx| self.servers.get(idx))
    }

    /// Build the contextual action bar based on current state
    fn build_action_bar(&self) -> ActionBar {
        let mut bar = ActionBar::new()
            .action('a', "Add")
            .danger('d', "Delete")
            .action('r', "Restart");

        // Context-sensitive Start/Stop
        if let Some(server) = self.selected_server() {
            match server.status {
                McpStatus::Running => bar = bar.action('s', "Stop"),
                McpStatus::Stopped | McpStatus::Error => bar = bar.action('s', "Start"),
                McpStatus::Starting => bar = bar.secondary('s', "Starting..."),
            }
        } else {
            bar = bar.secondary('s', "Start/Stop");
        }

        bar = bar.action('k', "Key").with_standard_hints();
        bar
    }

    /// Handle key events in list mode
    fn handle_list_key(&mut self, key: KeyEvent) -> ModalResult {
        match key.code {
            KeyCode::Char('a') if key.modifiers.is_empty() => {
                self.mode = McpMode::AddServer {
                    name: String::new(),
                    command: String::new(),
                    args: String::new(),
                    focus: AddServerFocus::Name,
                };
                ModalResult::Continue
            }
            KeyCode::Char('d') if key.modifiers.is_empty() => {
                if let Some(server) = self.selected_server() {
                    self.mode = McpMode::ConfirmDelete {
                        server_name: server.name.clone(),
                    };
                }
                ModalResult::Continue
            }
            KeyCode::Char('r') if key.modifiers.is_empty() => {
                if let Some(server) = self.selected_server() {
                    return ModalResult::Action(ModalAction::RestartMcpServer(server.name.clone()));
                }
                ModalResult::Continue
            }
            KeyCode::Char('s') if key.modifiers.is_empty() => {
                if let Some(server) = self.selected_server() {
                    let action = match server.status {
                        McpStatus::Running => ModalAction::StopMcpServer(server.name.clone()),
                        McpStatus::Stopped | McpStatus::Error => {
                            ModalAction::StartMcpServer(server.name.clone())
                        }
                        _ => return ModalResult::Continue,
                    };
                    return ModalResult::Action(action);
                }
                ModalResult::Continue
            }
            KeyCode::Char('k') if key.modifiers.is_empty() => {
                if let Some(server) = self.selected_server() {
                    self.mode = McpMode::SetAuth {
                        server_name: server.name.clone(),
                        api_key: String::new(),
                    };
                }
                ModalResult::Continue
            }
            KeyCode::Esc => ModalResult::Close,
            _ => {
                // Delegate to selection list
                match self.list.handle_key(key) {
                    SelectionResult::Selected(_) => ModalResult::Continue, // Just highlight, don't close
                    SelectionResult::Cancelled => ModalResult::Close,
                    SelectionResult::None => ModalResult::Continue,
                }
            }
        }
    }

    /// Handle key events in add server mode
    fn handle_add_server_key(&mut self, key: KeyEvent) -> ModalResult {
        if let McpMode::AddServer {
            ref mut name,
            ref mut command,
            ref mut args,
            ref mut focus,
        } = self.mode
        {
            match key.code {
                KeyCode::Tab => {
                    *focus = match focus {
                        AddServerFocus::Name => AddServerFocus::Command,
                        AddServerFocus::Command => AddServerFocus::Args,
                        AddServerFocus::Args => AddServerFocus::Name,
                    };
                    ModalResult::Continue
                }
                KeyCode::BackTab => {
                    *focus = match focus {
                        AddServerFocus::Name => AddServerFocus::Args,
                        AddServerFocus::Command => AddServerFocus::Name,
                        AddServerFocus::Args => AddServerFocus::Command,
                    };
                    ModalResult::Continue
                }
                KeyCode::Enter => {
                    if !name.is_empty() && !command.is_empty() {
                        let args_vec: Vec<String> =
                            args.split_whitespace().map(|s| s.to_string()).collect();
                        return ModalResult::Action(ModalAction::AddMcpServer {
                            name: name.clone(),
                            command: command.clone(),
                            args: args_vec,
                        });
                    }
                    ModalResult::Continue
                }
                KeyCode::Esc => {
                    self.mode = McpMode::List;
                    ModalResult::Continue
                }
                KeyCode::Char(c) => {
                    match focus {
                        AddServerFocus::Name => name.push(c),
                        AddServerFocus::Command => command.push(c),
                        AddServerFocus::Args => args.push(c),
                    }
                    ModalResult::Continue
                }
                KeyCode::Backspace => {
                    match focus {
                        AddServerFocus::Name => {
                            name.pop();
                        }
                        AddServerFocus::Command => {
                            command.pop();
                        }
                        AddServerFocus::Args => {
                            args.pop();
                        }
                    }
                    ModalResult::Continue
                }
                _ => ModalResult::Continue,
            }
        } else {
            ModalResult::Continue
        }
    }

    /// Handle key events in confirm delete mode
    fn handle_confirm_delete_key(&mut self, key: KeyEvent) -> ModalResult {
        if let McpMode::ConfirmDelete { ref server_name } = self.mode {
            match key.code {
                KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                    let name = server_name.clone();
                    self.mode = McpMode::List;
                    ModalResult::Action(ModalAction::RemoveMcpServer(name))
                }
                KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                    self.mode = McpMode::List;
                    ModalResult::Continue
                }
                _ => ModalResult::Continue,
            }
        } else {
            ModalResult::Continue
        }
    }

    /// Handle key events in set auth mode
    fn handle_set_auth_key(&mut self, key: KeyEvent) -> ModalResult {
        if let McpMode::SetAuth {
            ref server_name,
            ref mut api_key,
        } = self.mode
        {
            match key.code {
                KeyCode::Enter => {
                    if !api_key.is_empty() {
                        let action = ModalAction::AuthMcpServer {
                            name: server_name.clone(),
                            api_key: api_key.clone(),
                        };
                        self.mode = McpMode::List;
                        return ModalResult::Action(action);
                    }
                    ModalResult::Continue
                }
                KeyCode::Esc => {
                    self.mode = McpMode::List;
                    ModalResult::Continue
                }
                KeyCode::Char(c) => {
                    api_key.push(c);
                    ModalResult::Continue
                }
                KeyCode::Backspace => {
                    api_key.pop();
                    ModalResult::Continue
                }
                _ => ModalResult::Continue,
            }
        } else {
            ModalResult::Continue
        }
    }

    /// Render the list view with improved UX
    fn render_list(&self, area: Rect, buf: &mut Buffer) {
        // Clear background
        Clear.render(area, buf);

        let block = Block::default()
            .title(" MCP Servers ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(CYAN_PRIMARY))
            .style(Style::default().bg(SURFACE_1));

        let inner = block.inner(area);
        block.render(area, buf);

        if inner.height < 3 {
            return;
        }

        // Layout: search bar, separator, server list, separator, action bar
        let chunks = Layout::vertical([
            Constraint::Length(1), // Search bar
            Constraint::Length(1), // Separator
            Constraint::Min(1),    // Server list
            Constraint::Length(1), // Separator
            Constraint::Length(1), // Action bar
        ])
        .split(inner);

        // Render search bar
        let search_area = chunks[0];
        render_search_bar(
            search_area,
            buf,
            self.list.search_query(),
            "Search servers...",
        );

        // Render top separator
        let sep_line = "─".repeat(inner.width as usize);
        buf.set_string(
            chunks[1].x,
            chunks[1].y,
            &sep_line,
            Style::default().fg(BORDER),
        );

        // Render server list
        let list_area = chunks[2];
        if self.servers.is_empty() {
            let text = "No MCP servers configured. Press 'a' to add one.";
            buf.set_string(
                list_area.x + 1,
                list_area.y,
                text,
                Style::default().fg(TEXT_DIM),
            );
        } else {
            self.render_server_rows(list_area, buf);
        }

        // Render bottom separator
        buf.set_string(
            chunks[3].x,
            chunks[3].y,
            &sep_line,
            Style::default().fg(BORDER),
        );

        // Render action bar
        let action_bar = self.build_action_bar();
        let bar_area = chunks[4];
        action_bar.render(bar_area, buf);
    }

    /// Render individual server rows with improved formatting
    fn render_server_rows(&self, area: Rect, buf: &mut Buffer) {
        // Calculate column widths
        // Format:  > [*] name          Status     N tools   [+] OK
        let status_col_width = 10u16; // "Running" etc.
        let tools_col_width = 10u16; // "12 tools"
        let right_status_width = 18u16; // "[+] OK" or "[x] Auth required"

        for (i, server) in self.servers.iter().enumerate() {
            if i as u16 >= area.height {
                break;
            }

            let y = area.y + i as u16;
            let is_selected = self.list.selected_index() == Some(i);

            // Selection indicator
            let selector = if is_selected { " > " } else { "   " };
            let selector_style =
                Style::default().fg(if is_selected { CYAN_PRIMARY } else { TEXT_DIM });
            buf.set_string(area.x, y, selector, selector_style);

            // Status icon with color
            let icon = server.status.icon();
            let icon_style = Style::default().fg(server.status.color());
            buf.set_string(area.x + 3, y, icon, icon_style);

            // Server name
            let name_style = if is_selected {
                Style::default()
                    .fg(CYAN_PRIMARY)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(TEXT)
            };
            let name_max_len = (area.width as usize)
                .saturating_sub(5)  // selector + icon + space
                .saturating_sub(status_col_width as usize)
                .saturating_sub(tools_col_width as usize)
                .saturating_sub(right_status_width as usize);
            let display_name: String = if server.name.len() > name_max_len {
                format!("{}…", &server.name[..name_max_len.saturating_sub(1)])
            } else {
                server.name.clone()
            };
            buf.set_string(area.x + 5, y, &display_name, name_style);

            // Status text column
            let status_text = server.status.text();
            let status_style = Style::default().fg(server.status.color());
            let status_x =
                area.x + area.width - right_status_width - tools_col_width - status_col_width;
            buf.set_string(status_x, y, status_text, status_style);

            // Tool count column
            let tools_text = if server.tool_count > 0 {
                format!("{:>3} tools", server.tool_count)
            } else {
                "  - tools".to_string()
            };
            let tools_style = Style::default().fg(TEXT_DIM);
            let tools_x = area.x + area.width - right_status_width - tools_col_width;
            buf.set_string(tools_x, y, &tools_text, tools_style);

            // Right side status indicator
            let (right_text, right_style) = match server.status {
                McpStatus::Running => ("[+] OK", Style::default().fg(SUCCESS)),
                McpStatus::Error if server.requires_auth => {
                    ("[x] Auth required", Style::default().fg(ERROR))
                }
                McpStatus::Error => ("[x] Error", Style::default().fg(ERROR)),
                McpStatus::Starting => ("...", Style::default().fg(WARNING)),
                McpStatus::Stopped => ("", Style::default()),
            };
            if !right_text.is_empty() {
                let right_x = area.x + area.width - right_text.len() as u16 - 1;
                buf.set_string(right_x, y, right_text, right_style);
            }
        }
    }

    /// Render the add server form
    fn render_add_server(&self, area: Rect, buf: &mut Buffer) {
        if let McpMode::AddServer {
            ref name,
            ref command,
            ref args,
            focus,
        } = self.mode
        {
            Clear.render(area, buf);

            let block = Block::default()
                .title(" Add MCP Server ")
                .borders(Borders::ALL)
                .border_style(Style::default().fg(CYAN_PRIMARY))
                .style(Style::default().bg(SURFACE_1));

            let inner = block.inner(area);
            block.render(area, buf);

            let chunks = Layout::vertical([
                Constraint::Length(2), // Name field
                Constraint::Length(2), // Command field
                Constraint::Length(2), // Args field
                Constraint::Length(1), // Separator
                Constraint::Length(1), // Action bar
            ])
            .split(inner);

            // Name field
            let name_focused = focus == AddServerFocus::Name;
            let name_label_style = if name_focused {
                Style::default().fg(CYAN_PRIMARY)
            } else {
                Style::default().fg(TEXT_DIM)
            };
            buf.set_string(chunks[0].x, chunks[0].y, "Name:", name_label_style);
            let name_style = if name_focused {
                Style::default().fg(TEXT).add_modifier(Modifier::UNDERLINED)
            } else {
                Style::default().fg(TEXT)
            };
            buf.set_string(chunks[0].x + 6, chunks[0].y, name, name_style);
            if name_focused && name.is_empty() {
                buf.set_string(
                    chunks[0].x + 6,
                    chunks[0].y,
                    "server-name",
                    Style::default().fg(TEXT_MUTED),
                );
            }

            // Command field
            let cmd_focused = focus == AddServerFocus::Command;
            let cmd_label_style = if cmd_focused {
                Style::default().fg(CYAN_PRIMARY)
            } else {
                Style::default().fg(TEXT_DIM)
            };
            buf.set_string(chunks[1].x, chunks[1].y, "Command:", cmd_label_style);
            let cmd_style = if cmd_focused {
                Style::default().fg(TEXT).add_modifier(Modifier::UNDERLINED)
            } else {
                Style::default().fg(TEXT)
            };
            buf.set_string(chunks[1].x + 9, chunks[1].y, command, cmd_style);
            if cmd_focused && command.is_empty() {
                buf.set_string(
                    chunks[1].x + 9,
                    chunks[1].y,
                    "npx or path/to/binary",
                    Style::default().fg(TEXT_MUTED),
                );
            }

            // Args field
            let args_focused = focus == AddServerFocus::Args;
            let args_label_style = if args_focused {
                Style::default().fg(CYAN_PRIMARY)
            } else {
                Style::default().fg(TEXT_DIM)
            };
            buf.set_string(chunks[2].x, chunks[2].y, "Args:", args_label_style);
            let args_style = if args_focused {
                Style::default().fg(TEXT).add_modifier(Modifier::UNDERLINED)
            } else {
                Style::default().fg(TEXT)
            };
            buf.set_string(chunks[2].x + 6, chunks[2].y, args, args_style);
            if args_focused && args.is_empty() {
                buf.set_string(
                    chunks[2].x + 6,
                    chunks[2].y,
                    "arg1 arg2 ...",
                    Style::default().fg(TEXT_MUTED),
                );
            }

            // Separator
            let sep_line = "─".repeat(inner.width as usize);
            buf.set_string(
                chunks[3].x,
                chunks[3].y,
                &sep_line,
                Style::default().fg(BORDER),
            );

            // Action bar for form
            let form_bar = ActionBar::new()
                .hint("Tab", "next")
                .hint("Enter", "save")
                .hint("Esc", "cancel");
            form_bar.render(chunks[4], buf);
        }
    }

    /// Render the confirm delete dialog
    fn render_confirm_delete(&self, area: Rect, buf: &mut Buffer) {
        if let McpMode::ConfirmDelete { ref server_name } = self.mode {
            Clear.render(area, buf);

            let block = Block::default()
                .title(" Confirm Delete ")
                .borders(Borders::ALL)
                .border_style(Style::default().fg(WARNING))
                .style(Style::default().bg(SURFACE_1));

            let inner = block.inner(area);
            block.render(area, buf);

            // Warning message
            let text = format!("Delete server '{}'?", server_name);
            buf.set_string(inner.x + 1, inner.y, &text, Style::default().fg(TEXT));

            // Subtext
            buf.set_string(
                inner.x + 1,
                inner.y + 1,
                "This action cannot be undone.",
                Style::default().fg(TEXT_DIM),
            );

            // Action bar
            if inner.height >= 4 {
                let bar = ActionBar::new()
                    .danger('y', "Yes, Delete")
                    .action('n', "No, Cancel");
                let bar_area = Rect::new(inner.x, inner.y + inner.height - 1, inner.width, 1);
                bar.render(bar_area, buf);
            }
        }
    }

    /// Render the set auth form
    fn render_set_auth(&self, area: Rect, buf: &mut Buffer) {
        if let McpMode::SetAuth {
            ref server_name,
            ref api_key,
        } = self.mode
        {
            Clear.render(area, buf);

            let block = Block::default()
                .title(format!(" API Key for {} ", server_name))
                .borders(Borders::ALL)
                .border_style(Style::default().fg(CYAN_PRIMARY))
                .style(Style::default().bg(SURFACE_1));

            let inner = block.inner(area);
            block.render(area, buf);

            // API Key field
            buf.set_string(
                inner.x + 1,
                inner.y,
                "API Key:",
                Style::default().fg(TEXT_DIM),
            );

            // Mask the API key for security
            let masked: String = if api_key.is_empty() {
                "Enter your API key...".to_string()
            } else {
                "*".repeat(api_key.len())
            };
            let key_style = if api_key.is_empty() {
                Style::default().fg(TEXT_MUTED)
            } else {
                Style::default().fg(TEXT)
            };
            buf.set_string(inner.x + 10, inner.y, &masked, key_style);

            // Action bar
            if inner.height >= 3 {
                let bar = ActionBar::new().hint("Enter", "save").hint("Esc", "cancel");
                let bar_area = Rect::new(inner.x, inner.y + inner.height - 1, inner.width, 1);
                bar.render(bar_area, buf);
            }
        }
    }
}

impl Modal for McpManagerModal {
    fn title(&self) -> &str {
        "MCP Servers"
    }

    fn desired_height(&self, max_height: u16, _width: u16) -> u16 {
        match &self.mode {
            McpMode::List => {
                let items = self.servers.len() as u16;
                // 2 (border) + 1 (search) + 1 (sep) + items + 1 (sep) + 1 (action bar)
                (items + 6).min(max_height).max(10) // min 10 rows for better UX
            }
            McpMode::AddServer { .. } => 11,
            McpMode::ConfirmDelete { .. } => 7,
            McpMode::SetAuth { .. } => 6,
        }
    }

    fn render(&self, area: Rect, buf: &mut Buffer) {
        match &self.mode {
            McpMode::List => self.render_list(area, buf),
            McpMode::AddServer { .. } => self.render_add_server(area, buf),
            McpMode::ConfirmDelete { .. } => self.render_confirm_delete(area, buf),
            McpMode::SetAuth { .. } => self.render_set_auth(area, buf),
        }
    }

    fn handle_key(&mut self, key: KeyEvent) -> ModalResult {
        match &self.mode {
            McpMode::List => self.handle_list_key(key),
            McpMode::AddServer { .. } => self.handle_add_server_key(key),
            McpMode::ConfirmDelete { .. } => self.handle_confirm_delete_key(key),
            McpMode::SetAuth { .. } => self.handle_set_auth_key(key),
        }
    }

    fn key_hints(&self) -> Vec<(&'static str, &'static str)> {
        match &self.mode {
            McpMode::List => vec![
                ("↑↓", "navigate"),
                ("a", "add"),
                ("d", "delete"),
                ("r", "restart"),
                ("s", "start/stop"),
                ("k", "api key"),
                ("Esc", "close"),
            ],
            McpMode::AddServer { .. } => {
                vec![("Tab", "next field"), ("Enter", "save"), ("Esc", "cancel")]
            }
            McpMode::ConfirmDelete { .. } => vec![("Y", "confirm"), ("N", "cancel")],
            McpMode::SetAuth { .. } => vec![("Enter", "save"), ("Esc", "cancel")],
        }
    }

    fn on_cancel(&mut self) -> CancelBehavior {
        match &self.mode {
            McpMode::List => CancelBehavior::Close,
            _ => {
                self.mode = McpMode::List;
                CancelBehavior::Handled
            }
        }
    }

    fn is_searchable(&self) -> bool {
        matches!(self.mode, McpMode::List)
    }

    fn search_placeholder(&self) -> Option<&str> {
        Some("Search servers...")
    }
}
