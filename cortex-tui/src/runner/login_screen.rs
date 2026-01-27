//! Login Screen TUI
//!
//! Minimalist login screen with Brain widget and selection options.

use std::io::stdout;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::Result;
use crossterm::event::{
    self, Event, KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph};
use tokio::sync::mpsc;

use cortex_core::widgets::Brain;
use cortex_login::{SecureAuthData, save_auth_with_fallback};

use crate::selection::TextSelection;
use crate::ui::text_utils::{MIN_TERMINAL_WIDTH, adaptive_hints, truncate_with_ellipsis};

// ============================================================================
// Constants
// ============================================================================

const API_BASE_URL: &str = "https://api.cortex.foundation";
const AUTH_BASE_URL: &str = "https://auth.cortex.foundation";
const CORTEX_GREEN: Color = Color::Rgb(0x00, 0xFF, 0xA3);
const TEXT_MUTED: Color = Color::Rgb(0x6b, 0x6b, 0x7b);

// ============================================================================
// Login Screen State
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginState {
    Menu,
    WaitingForAuth,
    ApiKeyInfo,
    Success,
    Failed,
    Exit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoginResult {
    LoggedIn,
    ContinueWithApiKey,
    Exit,
    Failed(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MenuOption {
    Login,
    ApiKey,
    Exit,
}

impl MenuOption {
    fn all() -> &'static [MenuOption] {
        &[MenuOption::Login, MenuOption::ApiKey, MenuOption::Exit]
    }

    fn label(&self) -> &'static str {
        match self {
            MenuOption::Login => "Login",
            MenuOption::ApiKey => "API Key",
            MenuOption::Exit => "Exit",
        }
    }
}

// ============================================================================
// Async Messages
// ============================================================================

#[derive(Debug)]
enum AsyncMessage {
    DeviceCodeReceived {
        user_code: String,
        device_code: String,
        verification_uri: String,
    },
    DeviceCodeError(String),
    TokenReceived,
    TokenError(String),
}

// ============================================================================
// Login Screen
// ============================================================================

pub struct LoginScreen {
    state: LoginState,
    selected_option: usize,
    frame_count: u64,
    error_message: Option<String>,
    user_code: Option<String>,
    verification_uri: Option<String>,
    cortex_home: PathBuf,
    message: Option<String>,
    async_rx: Option<mpsc::Receiver<AsyncMessage>>,
    text_selection: TextSelection,
    copied_notification: Option<Instant>,
}

impl LoginScreen {
    pub fn new(cortex_home: PathBuf, message: Option<String>) -> Self {
        Self {
            state: LoginState::Menu,
            selected_option: 0,
            frame_count: 0,
            error_message: None,
            user_code: None,
            verification_uri: None,
            cortex_home,
            message,
            async_rx: None,
            text_selection: TextSelection::new(),
            copied_notification: None,
        }
    }

    pub async fn run(&mut self) -> Result<LoginResult> {
        crossterm::terminal::enable_raw_mode()?;
        let mut stdout = stdout();
        crossterm::execute!(
            stdout,
            crossterm::terminal::EnterAlternateScreen,
            crossterm::event::EnableMouseCapture
        )?;

        init_panic_hook();

        let backend = CrosstermBackend::new(stdout);
        let mut terminal = Terminal::new(backend)?;
        terminal.hide_cursor()?;

        let result = self.run_loop(&mut terminal).await;

        terminal.show_cursor()?;
        crossterm::execute!(
            terminal.backend_mut(),
            crossterm::terminal::LeaveAlternateScreen,
            crossterm::event::DisableMouseCapture
        )?;
        crossterm::terminal::disable_raw_mode()?;

        result
    }

    async fn run_loop(
        &mut self,
        terminal: &mut Terminal<CrosstermBackend<std::io::Stdout>>,
    ) -> Result<LoginResult> {
        loop {
            self.frame_count = self.frame_count.wrapping_add(1);

            // Clear copied notification after 2 seconds
            if let Some(notif_time) = self.copied_notification {
                if notif_time.elapsed() > Duration::from_secs(2) {
                    self.copied_notification = None;
                }
            }

            terminal.draw(|f| {
                self.render(f);
                // Apply selection highlight over the rendered content
                self.apply_selection_highlight(f.buffer_mut());
            })?;

            // Check async messages (non-blocking)
            self.process_async_messages();

            // Handle events with short timeout for animation
            if event::poll(Duration::from_millis(16))? {
                match event::read()? {
                    Event::Key(key) => {
                        if let Some(result) = self.handle_key(key, terminal) {
                            return Ok(result);
                        }
                    }
                    Event::Mouse(mouse) => {
                        self.handle_mouse(mouse, terminal)?;
                    }
                    _ => {}
                }
            }

            match self.state {
                LoginState::Success => return Ok(LoginResult::LoggedIn),
                LoginState::Exit => return Ok(LoginResult::Exit),
                LoginState::Failed => {
                    let msg = self.error_message.clone().unwrap_or_default();
                    return Ok(LoginResult::Failed(msg));
                }
                _ => {}
            }
        }
    }

    fn process_async_messages(&mut self) {
        // Collect messages first to avoid borrow issues
        let messages: Vec<AsyncMessage> = if let Some(ref mut rx) = self.async_rx {
            let mut msgs = Vec::new();
            while let Ok(msg) = rx.try_recv() {
                msgs.push(msg);
            }
            msgs
        } else {
            Vec::new()
        };

        // Process collected messages
        for msg in messages {
            match msg {
                AsyncMessage::DeviceCodeReceived {
                    user_code,
                    device_code,
                    verification_uri: _,
                } => {
                    // Build auth URL directly (don't rely on backend)
                    let auth_url = format!("{}/device", AUTH_BASE_URL);
                    self.user_code = Some(user_code.clone());
                    self.verification_uri = Some(auth_url.clone());

                    // Open browser with suppressed output
                    let link_url = format!("{}?code={}", auth_url, user_code);
                    #[cfg(target_os = "macos")]
                    {
                        let _ = std::process::Command::new("open")
                            .arg(&link_url)
                            .stdout(std::process::Stdio::null())
                            .stderr(std::process::Stdio::null())
                            .spawn();
                    }
                    #[cfg(target_os = "linux")]
                    {
                        let _ = std::process::Command::new("xdg-open")
                            .arg(&link_url)
                            .stdout(std::process::Stdio::null())
                            .stderr(std::process::Stdio::null())
                            .spawn();
                    }
                    #[cfg(target_os = "windows")]
                    {
                        let _ = std::process::Command::new("cmd")
                            .args(["/C", "start", "", &link_url])
                            .stdout(std::process::Stdio::null())
                            .stderr(std::process::Stdio::null())
                            .spawn();
                    }

                    // Start token polling
                    let cortex_home = self.cortex_home.clone();
                    let tx = self.create_async_channel();
                    tokio::spawn(async move {
                        poll_for_token_async(cortex_home, device_code, tx).await;
                    });
                }
                AsyncMessage::DeviceCodeError(e) => {
                    self.state = LoginState::Menu;
                    self.error_message = Some(e);
                }
                AsyncMessage::TokenReceived => {
                    self.state = LoginState::Success;
                }
                AsyncMessage::TokenError(e) => {
                    self.state = LoginState::Menu;
                    self.error_message = Some(e);
                }
            }
        }
    }

    fn create_async_channel(&mut self) -> mpsc::Sender<AsyncMessage> {
        let (tx, rx) = mpsc::channel(16);
        self.async_rx = Some(rx);
        tx
    }

    fn handle_key(
        &mut self,
        key: KeyEvent,
        terminal: &mut Terminal<CrosstermBackend<std::io::Stdout>>,
    ) -> Option<LoginResult> {
        // Handle Ctrl+C for copy globally
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            if self.text_selection.has_selection() {
                let _ = self.copy_selection_to_clipboard(terminal);
                self.text_selection.clear();
            }
            return None;
        }

        match self.state {
            LoginState::Menu => self.handle_menu_key(key),
            LoginState::WaitingForAuth => self.handle_waiting_key(key),
            LoginState::ApiKeyInfo => self.handle_api_key_info_key(key),
            _ => None,
        }
    }

    fn handle_menu_key(&mut self, key: KeyEvent) -> Option<LoginResult> {
        match key.code {
            KeyCode::Up | KeyCode::Char('k') => {
                if self.selected_option > 0 {
                    self.selected_option -= 1;
                }
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if self.selected_option < MenuOption::all().len() - 1 {
                    self.selected_option += 1;
                }
            }
            KeyCode::Enter => {
                return self.select_option();
            }
            KeyCode::Char('q') | KeyCode::Char('Q') | KeyCode::Esc => {
                return Some(LoginResult::Exit);
            }
            _ => {}
        }
        None
    }

    fn select_option(&mut self) -> Option<LoginResult> {
        match MenuOption::all()[self.selected_option] {
            MenuOption::Login => {
                self.start_device_code_flow();
                None
            }
            MenuOption::ApiKey => {
                self.state = LoginState::ApiKeyInfo;
                None
            }
            MenuOption::Exit => Some(LoginResult::Exit),
        }
    }

    fn handle_waiting_key(&mut self, key: KeyEvent) -> Option<LoginResult> {
        if let KeyCode::Esc = key.code {
            self.state = LoginState::Menu;
            self.error_message = None;
            self.async_rx = None;
        }
        None
    }

    fn handle_api_key_info_key(&mut self, key: KeyEvent) -> Option<LoginResult> {
        match key.code {
            KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q') => {
                self.state = LoginState::Menu;
            }
            _ => {}
        }
        None
    }

    fn start_device_code_flow(&mut self) {
        self.state = LoginState::WaitingForAuth;
        self.error_message = None;
        self.user_code = None;
        self.verification_uri = None;

        let tx = self.create_async_channel();
        tokio::spawn(async move {
            request_device_code_async(tx).await;
        });
    }

    fn render(&self, f: &mut ratatui::Frame) {
        let area = f.area();
        f.render_widget(Clear, area);

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(2),
                Constraint::Length(12),
                Constraint::Length(2),
                Constraint::Min(6),
                Constraint::Length(2),
            ])
            .split(area);

        // Brain
        let brain = Brain::new().with_frame(self.frame_count).centered();
        f.render_widget(brain, chunks[1]);

        // Message
        let message_text = self.message.as_deref().unwrap_or("You are not logged in.");
        let message = Paragraph::new(message_text)
            .style(Style::default().fg(TEXT_MUTED))
            .alignment(Alignment::Center);
        f.render_widget(message, chunks[2]);

        // Content
        match self.state {
            LoginState::Menu => self.render_menu(f, chunks[3]),
            LoginState::WaitingForAuth => self.render_waiting(f, chunks[3]),
            LoginState::ApiKeyInfo => self.render_api_key_info(f, chunks[3]),
            _ => {}
        }

        // Error
        if let Some(ref error) = self.error_message {
            self.render_error(f, error, chunks[3]);
        }

        // Footer
        self.render_footer(f, chunks[4]);
    }

    fn render_menu(&self, f: &mut ratatui::Frame, area: Rect) {
        if area.width < MIN_TERMINAL_WIDTH {
            // Minimal fallback for very narrow terminals
            let msg = truncate_with_ellipsis("Login Menu", area.width.saturating_sub(2) as usize);
            let fallback = Paragraph::new(msg)
                .style(Style::default().fg(TEXT_MUTED))
                .alignment(Alignment::Center);
            f.render_widget(fallback, area);
            return;
        }

        let menu_height = MenuOption::all().len() as u16;
        let menu_area = centered_rect(40, menu_height + 2, area);

        let mut lines: Vec<Line> = Vec::new();

        for (i, option) in MenuOption::all().iter().enumerate() {
            let is_selected = i == self.selected_option;
            let prefix = if is_selected { "▶ " } else { "  " };

            let style = if is_selected {
                Style::default()
                    .fg(CORTEX_GREEN)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };

            lines.push(Line::from(vec![
                Span::styled(prefix, style),
                Span::styled(option.label(), style),
            ]));
        }

        let menu = Paragraph::new(lines).alignment(Alignment::Center);
        f.render_widget(menu, menu_area);
    }

    fn render_waiting(&self, f: &mut ratatui::Frame, area: Rect) {
        if area.width < MIN_TERMINAL_WIDTH {
            // Minimal fallback for very narrow terminals
            let spinner_frames = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];
            let spinner = spinner_frames[(self.frame_count / 8 % 10) as usize];
            let msg = truncate_with_ellipsis(
                &format!("{} Authenticating...", spinner),
                area.width.saturating_sub(2) as usize,
            );
            let fallback = Paragraph::new(msg)
                .style(Style::default().fg(CORTEX_GREEN))
                .alignment(Alignment::Center);
            f.render_widget(fallback, area);
            return;
        }

        let content_area = centered_rect(70, 8, area);
        let max_content_width = content_area.width.saturating_sub(2) as usize;

        let spinner_frames = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];
        let spinner = spinner_frames[(self.frame_count / 8 % 10) as usize];

        let mut lines = vec![
            Line::from(Span::styled(
                format!("{} Waiting for authentication...", spinner),
                Style::default().fg(CORTEX_GREEN),
            )),
            Line::from(""),
        ];

        if let Some(ref uri) = self.verification_uri {
            // Truncate long URIs to fit available width
            let truncated_uri = truncate_with_ellipsis(uri, max_content_width.saturating_sub(7));
            lines.push(Line::from(vec![
                Span::styled("Visit: ", Style::default().fg(TEXT_MUTED)),
                Span::styled(truncated_uri, Style::default().fg(Color::Cyan)),
            ]));
        }

        if let Some(ref code) = self.user_code {
            lines.push(Line::from(""));
            lines.push(Line::from(vec![
                Span::styled("Code:  ", Style::default().fg(TEXT_MUTED)),
                Span::styled(
                    code,
                    Style::default()
                        .fg(CORTEX_GREEN)
                        .add_modifier(Modifier::BOLD),
                ),
                // Show "Copied!" notification
                if self.copied_notification.is_some() {
                    Span::styled("  ✓ Copied!", Style::default().fg(CORTEX_GREEN))
                } else {
                    Span::styled("  (Ctrl+C to copy)", Style::default().fg(TEXT_MUTED))
                },
            ]));
        }

        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            "Press Esc to cancel | Drag to select text",
            Style::default().fg(TEXT_MUTED),
        )));

        let content = Paragraph::new(lines).alignment(Alignment::Center);
        f.render_widget(content, content_area);
    }

    fn render_api_key_info(&self, f: &mut ratatui::Frame, area: Rect) {
        if area.width < MIN_TERMINAL_WIDTH {
            // Minimal fallback for very narrow terminals
            let msg = truncate_with_ellipsis("Use API Key", area.width.saturating_sub(2) as usize);
            let fallback = Paragraph::new(msg)
                .style(Style::default().fg(CORTEX_GREEN))
                .alignment(Alignment::Center);
            f.render_widget(fallback, area);
            return;
        }

        let content_area = centered_rect(60, 8, area);
        let max_content_width = content_area.width.saturating_sub(4) as usize;

        // Truncate longer lines if terminal is narrow
        let env_instruction = truncate_with_ellipsis(
            "Set the CORTEX_AUTH_TOKEN environment variable:",
            max_content_width,
        );
        let export_cmd =
            truncate_with_ellipsis("  export CORTEX_AUTH_TOKEN=your-token", max_content_width);
        let restart_msg = truncate_with_ellipsis("Then restart Cortex.", max_content_width);
        let back_hint = truncate_with_ellipsis("Press Enter or Esc to go back", max_content_width);

        let lines = vec![
            Line::from(Span::styled(
                "Using API Key",
                Style::default()
                    .fg(CORTEX_GREEN)
                    .add_modifier(Modifier::BOLD),
            )),
            Line::from(""),
            Line::from(env_instruction),
            Line::from(""),
            Line::from(Span::styled(export_cmd, Style::default().fg(Color::Cyan))),
            Line::from(""),
            Line::from(Span::styled(restart_msg, Style::default().fg(TEXT_MUTED))),
            Line::from(""),
            Line::from(Span::styled(back_hint, Style::default().fg(TEXT_MUTED))),
        ];

        let content = Paragraph::new(lines).alignment(Alignment::Center);
        f.render_widget(content, content_area);
    }

    fn render_error(&self, f: &mut ratatui::Frame, error: &str, area: Rect) {
        let error_area = Rect::new(
            area.x,
            area.y + area.height.saturating_sub(3),
            area.width,
            2,
        );

        let error_widget = Paragraph::new(error)
            .style(Style::default().fg(Color::Red))
            .alignment(Alignment::Center);
        f.render_widget(error_widget, error_area);
    }

    fn render_footer(&self, f: &mut ratatui::Frame, area: Rect) {
        if area.width < 10 {
            return; // Too narrow to render footer
        }

        let hints: &[(&str, &str)] = match self.state {
            LoginState::Menu => &[("↑↓", "navigate"), ("Enter", "select"), ("Q", "close")],
            LoginState::WaitingForAuth => &[("Esc", "cancel")],
            LoginState::ApiKeyInfo => &[("Enter", "close"), ("Esc", "close")],
            _ => &[],
        };

        let hint_text = adaptive_hints(hints, area.width as usize);

        let footer = Paragraph::new(hint_text)
            .style(Style::default().fg(TEXT_MUTED))
            .alignment(Alignment::Center);
        f.render_widget(footer, area);
    }

    // ========================================================================
    // TEXT SELECTION & CLIPBOARD
    // ========================================================================

    fn handle_mouse(
        &mut self,
        mouse: MouseEvent,
        terminal: &mut Terminal<CrosstermBackend<std::io::Stdout>>,
    ) -> Result<()> {
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                self.text_selection.start_selection(mouse.column, mouse.row);
            }
            MouseEventKind::Drag(MouseButton::Left) => {
                self.text_selection
                    .update_selection(mouse.column, mouse.row);
            }
            MouseEventKind::Up(MouseButton::Left) => {
                self.text_selection.finish_selection();
            }
            MouseEventKind::Up(MouseButton::Right) => {
                // Right-click to copy
                if self.text_selection.has_selection() {
                    self.copy_selection_to_clipboard(terminal)?;
                    self.text_selection.clear();
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn apply_selection_highlight(&self, buf: &mut ratatui::buffer::Buffer) {
        let Some(((start_col, start_row), (end_col, end_row))) = self.text_selection.get_bounds()
        else {
            return;
        };

        let selection_bg = Color::Rgb(60, 100, 140);
        let area = buf.area;

        for row in start_row..=end_row {
            if row < area.y || row >= area.y + area.height {
                continue;
            }

            let col_start = if row == start_row { start_col } else { area.x };
            let col_end = if row == end_row {
                end_col
            } else {
                area.x + area.width - 1
            };

            for col in col_start..=col_end {
                if col < area.x || col >= area.x + area.width {
                    continue;
                }
                if let Some(cell) = buf.cell_mut((col, row)) {
                    cell.set_bg(selection_bg);
                }
            }
        }
    }

    fn copy_selection_to_clipboard(
        &mut self,
        terminal: &mut Terminal<CrosstermBackend<std::io::Stdout>>,
    ) -> Result<()> {
        let Some(((start_col, start_row), (end_col, end_row))) = self.text_selection.get_bounds()
        else {
            return Ok(());
        };

        // Render to get the current buffer content
        let mut selected_text = String::new();

        terminal.draw(|f| {
            self.render(f);
            let buf = f.buffer_mut();
            let screen_width = buf.area.width;
            let screen_height = buf.area.height;

            for row in start_row..=end_row {
                if row >= screen_height {
                    break;
                }

                let col_start = if row == start_row { start_col } else { 0 };
                let col_end = if row == end_row {
                    end_col
                } else {
                    screen_width.saturating_sub(1)
                };

                let mut line = String::new();
                for col in col_start..=col_end {
                    if col >= screen_width {
                        break;
                    }
                    if let Some(cell) = buf.cell((col, row)) {
                        line.push_str(cell.symbol());
                    }
                }

                if !selected_text.is_empty() {
                    selected_text.push('\n');
                }
                selected_text.push_str(line.trim_end());
            }
        })?;

        if !selected_text.is_empty() {
            // Show notification immediately - clipboard copy happens in background on Linux
            self.copied_notification = Some(Instant::now());

            #[cfg(target_os = "linux")]
            {
                // Spawn thread to avoid blocking UI - Linux clipboard needs to wait for manager
                std::thread::spawn(move || {
                    if let Ok(mut clipboard) = arboard::Clipboard::new() {
                        use arboard::SetExtLinux;
                        let _ = clipboard.set().wait().text(selected_text);
                    }
                });
            }

            #[cfg(not(target_os = "linux"))]
            {
                if let Ok(mut clipboard) = arboard::Clipboard::new() {
                    let _ = clipboard.set_text(&selected_text);
                }
            }
        }

        Ok(())
    }
}

// ============================================================================
// Async Functions
// ============================================================================

async fn request_device_code_async(tx: mpsc::Sender<AsyncMessage>) {
    let client = match cortex_engine::create_default_client() {
        Ok(c) => c,
        Err(e) => {
            let _ = tx.send(AsyncMessage::DeviceCodeError(e.to_string())).await;
            return;
        }
    };

    let response = match client
        .post(format!("{}/auth/device/code", API_BASE_URL))
        .json(&serde_json::json!({
            "device_name": hostname::get()
                .map(|h| h.to_string_lossy().to_string())
                .unwrap_or_else(|_| "Cortex CLI".to_string()),
            "scopes": ["chat", "models"]
        }))
        .send()
        .await
    {
        Ok(r) => r,
        Err(e) => {
            let _ = tx
                .send(AsyncMessage::DeviceCodeError(format!(
                    "Network error: {}",
                    e
                )))
                .await;
            return;
        }
    };

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();

        let error = if status.as_u16() == 403 {
            "Cannot connect to Cortex API. Service may be unavailable.".to_string()
        } else if status.as_u16() == 429 {
            "Too many login attempts. Please wait.".to_string()
        } else {
            format!("API error ({}): {}", status, body)
        };

        let _ = tx.send(AsyncMessage::DeviceCodeError(error)).await;
        return;
    }

    #[derive(serde::Deserialize)]
    struct DeviceCodeResponse {
        user_code: String,
        device_code: String,
        verification_uri: String,
    }

    match response.json::<DeviceCodeResponse>().await {
        Ok(data) => {
            let _ = tx
                .send(AsyncMessage::DeviceCodeReceived {
                    user_code: data.user_code,
                    device_code: data.device_code,
                    verification_uri: data.verification_uri,
                })
                .await;
        }
        Err(e) => {
            let _ = tx
                .send(AsyncMessage::DeviceCodeError(format!("Parse error: {}", e)))
                .await;
        }
    }
}

async fn poll_for_token_async(
    cortex_home: PathBuf,
    device_code: String,
    tx: mpsc::Sender<AsyncMessage>,
) {
    let client = match cortex_engine::create_default_client() {
        Ok(c) => c,
        Err(e) => {
            let _ = tx.send(AsyncMessage::TokenError(e.to_string())).await;
            return;
        }
    };

    let interval = Duration::from_secs(5);
    let max_attempts = 180;

    for _ in 0..max_attempts {
        tokio::time::sleep(interval).await;

        let response = match client
            .post(format!("{}/auth/device/token", API_BASE_URL))
            .json(&serde_json::json!({ "device_code": device_code }))
            .send()
            .await
        {
            Ok(r) => r,
            Err(_) => continue,
        };

        let status = response.status();
        let body = response.text().await.unwrap_or_default();

        if status.is_success() {
            #[derive(serde::Deserialize)]
            struct TokenResponse {
                access_token: String,
                refresh_token: String,
            }

            if let Ok(token) = serde_json::from_str::<TokenResponse>(&body) {
                let expires_at = chrono::Utc::now().timestamp() + 3600;
                let auth_data = SecureAuthData::with_oauth(
                    token.access_token,
                    Some(token.refresh_token),
                    Some(expires_at),
                );

                // Use save_auth_with_fallback for automatic keyring -> encrypted file fallback
                // This handles Windows Credential Manager limitations gracefully
                match save_auth_with_fallback(&cortex_home, &auth_data) {
                    Ok(mode) => {
                        tracing::info!("Auth credentials saved using {:?} storage", mode);
                        let _ = tx.send(AsyncMessage::TokenReceived).await;
                        return;
                    }
                    Err(e) => {
                        tracing::error!("Failed to save auth credentials: {}", e);
                        let _ = tx
                            .send(AsyncMessage::TokenError(format!(
                                "Failed to save credentials: {}",
                                e
                            )))
                            .await;
                        return;
                    }
                }
            }
            continue;
        }

        if let Ok(error) = serde_json::from_str::<serde_json::Value>(&body) {
            if let Some(err) = error.get("error").and_then(|e| e.as_str()) {
                match err {
                    "authorization_pending" | "slow_down" => continue,
                    "expired_token" => {
                        let _ = tx
                            .send(AsyncMessage::TokenError("Device code expired".to_string()))
                            .await;
                        return;
                    }
                    "access_denied" => {
                        let _ = tx
                            .send(AsyncMessage::TokenError("Access denied".to_string()))
                            .await;
                        return;
                    }
                    _ => {}
                }
            }
        }
    }

    let _ = tx
        .send(AsyncMessage::TokenError(
            "Authentication timed out".to_string(),
        ))
        .await;
}

fn centered_rect(percent_x: u16, height: u16, r: Rect) -> Rect {
    let popup_width = r.width * percent_x / 100;
    let x = r.x + (r.width.saturating_sub(popup_width)) / 2;
    let y = r.y + (r.height.saturating_sub(height)) / 2;
    Rect::new(x, y, popup_width, height)
}

fn init_panic_hook() {
    let original_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic_info| {
        let _ = crossterm::terminal::disable_raw_mode();
        let _ = crossterm::execute!(std::io::stdout(), crossterm::terminal::LeaveAlternateScreen);
        original_hook(panic_info);
    }));
}
