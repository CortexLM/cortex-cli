//! Login Screen - Inline CLI
//!
//! Minimalist inline login screen with animation, no full-screen takeover.

use std::io::{Write, stdout};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::Result;
use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyEvent},
    execute, queue,
    style::{Color, Print, ResetColor, SetForegroundColor},
    terminal::{Clear, ClearType},
};
use tokio::sync::mpsc;

use cortex_login::{SecureAuthData, save_auth_with_fallback};
use cortex_tui_components::spinner::SpinnerStyle;

// ============================================================================
// Constants
// ============================================================================

const API_BASE_URL: &str = "https://api.cortex.foundation";
const AUTH_BASE_URL: &str = "https://auth.cortex.foundation";
const RENDER_LINES: u16 = 12; // Number of lines we use for rendering

// Colors
const PRIMARY: Color = Color::Rgb {
    r: 0x00,
    g: 0xFF,
    b: 0xA3,
};
const DIM: Color = Color::Rgb {
    r: 0x6b,
    g: 0x6b,
    b: 0x7b,
};
const CYAN: Color = Color::Cyan;

// ============================================================================
// Login Screen State
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginState {
    SelectMethod,
    WaitingForAuth,
    Success,
    Failed,
    Exit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LoginMethod {
    CortexAccount,
    ApiKey,
    Exit,
}

impl LoginMethod {
    fn all() -> &'static [LoginMethod] {
        &[
            LoginMethod::CortexAccount,
            LoginMethod::ApiKey,
            LoginMethod::Exit,
        ]
    }

    fn label(&self) -> &'static str {
        match self {
            LoginMethod::CortexAccount => "Cortex Foundation account",
            LoginMethod::ApiKey => "API Key",
            LoginMethod::Exit => "Exit",
        }
    }

    fn description(&self) -> &'static str {
        match self {
            LoginMethod::CortexAccount => "Pro, Max, Scale, or Enterprise subscription",
            LoginMethod::ApiKey => "For API access without subscription",
            LoginMethod::Exit => "",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoginResult {
    LoggedIn,
    ContinueWithApiKey,
    Exit,
    Failed(String),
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
    selected_method: usize,
    frame_count: u64,
    error_message: Option<String>,
    user_code: Option<String>,
    verification_uri: Option<String>,
    cortex_home: PathBuf,
    message: Option<String>,
    async_rx: Option<mpsc::Receiver<AsyncMessage>>,
    copied_notification: Option<Instant>,
}

impl LoginScreen {
    pub fn new(cortex_home: PathBuf, message: Option<String>) -> Self {
        Self {
            state: LoginState::SelectMethod,
            selected_method: 0,
            frame_count: 0,
            error_message: None,
            user_code: None,
            verification_uri: None,
            cortex_home,
            message,
            async_rx: None,
            copied_notification: None,
        }
    }

    pub async fn run(&mut self) -> Result<LoginResult> {
        let mut stdout = stdout();

        // Add 1 empty line to separate from previous output
        println!();

        // Print empty lines to make space for our render area
        for _ in 0..RENDER_LINES {
            println!();
        }

        // Move cursor back up to start of render area
        execute!(stdout, cursor::MoveUp(RENDER_LINES))?;

        crossterm::terminal::enable_raw_mode()?;
        execute!(stdout, cursor::Hide)?;

        init_panic_hook();

        let result = self.run_loop(&mut stdout).await;

        // Cleanup
        execute!(stdout, cursor::Show)?;
        crossterm::terminal::disable_raw_mode()?;
        println!();

        result
    }

    async fn run_loop(&mut self, stdout: &mut std::io::Stdout) -> Result<LoginResult> {
        // Flush any pending input events to prevent stale keypresses
        while event::poll(Duration::from_millis(0))? {
            let _ = event::read()?;
        }

        // Small delay to let terminal settle
        std::thread::sleep(Duration::from_millis(50));

        // Flush again after delay
        while event::poll(Duration::from_millis(0))? {
            let _ = event::read()?;
        }

        loop {
            self.frame_count = self.frame_count.wrapping_add(1);

            // Clear copied notification after 2 seconds
            if let Some(notif_time) = self.copied_notification {
                if notif_time.elapsed() > Duration::from_secs(2) {
                    self.copied_notification = None;
                }
            }

            // Render
            self.render(stdout)?;

            // Check async messages
            self.process_async_messages();

            // Handle events - only process KeyPress, not KeyRelease or KeyRepeat
            if event::poll(Duration::from_millis(80))? {
                if let Event::Key(key) = event::read()? {
                    // Filter to only handle key press events (not release)
                    if key.kind == crossterm::event::KeyEventKind::Press {
                        if let Some(result) = self.handle_key(key) {
                            // Move cursor to end of render area before returning
                            execute!(stdout, cursor::MoveDown(RENDER_LINES))?;
                            return Ok(result);
                        }
                    }
                }
            }

            match self.state {
                LoginState::Success => {
                    execute!(stdout, cursor::MoveDown(RENDER_LINES))?;
                    return Ok(LoginResult::LoggedIn);
                }
                LoginState::Exit => {
                    execute!(stdout, cursor::MoveDown(RENDER_LINES))?;
                    return Ok(LoginResult::Exit);
                }
                LoginState::Failed => {
                    execute!(stdout, cursor::MoveDown(RENDER_LINES))?;
                    let msg = self.error_message.clone().unwrap_or_default();
                    return Ok(LoginResult::Failed(msg));
                }
                _ => {}
            }
        }
    }

    fn render(&self, stdout: &mut std::io::Stdout) -> Result<()> {
        match self.state {
            LoginState::SelectMethod => self.render_select_method(stdout)?,
            LoginState::WaitingForAuth => self.render_waiting(stdout)?,
            _ => {}
        }

        stdout.flush()?;

        // Move cursor back up to start for next frame
        execute!(stdout, cursor::MoveUp(RENDER_LINES))?;

        Ok(())
    }

    fn render_select_method(&self, stdout: &mut std::io::Stdout) -> Result<()> {
        let version = env!("CARGO_PKG_VERSION");

        // Line 1: Separator line
        queue!(
            stdout,
            Clear(ClearType::CurrentLine),
            SetForegroundColor(DIM),
            Print("────────────────────────────────────────────────────────────"),
            ResetColor,
            Print("\n")
        )?;

        // Line 2: Welcome message
        queue!(
            stdout,
            Clear(ClearType::CurrentLine),
            SetForegroundColor(PRIMARY),
            Print("Welcome to Cortex CLI"),
            SetForegroundColor(DIM),
            Print(format!(" v{}", version)),
            ResetColor,
            Print("\n")
        )?;

        // Line 3: Description
        queue!(
            stdout,
            Clear(ClearType::CurrentLine),
            SetForegroundColor(DIM),
            Print("Cortex can be used with your Cortex Foundation account or API key."),
            ResetColor,
            Print("\n")
        )?;

        // Line 4: Empty
        queue!(stdout, Clear(ClearType::CurrentLine), Print("\n"))?;

        // Line 5: Select header
        queue!(
            stdout,
            Clear(ClearType::CurrentLine),
            Print(" Select login method:"),
            Print("\n")
        )?;

        // Line 6: Empty
        queue!(stdout, Clear(ClearType::CurrentLine), Print("\n"))?;

        // Lines 7-9: Method options
        for (i, method) in LoginMethod::all().iter().enumerate() {
            let is_selected = i == self.selected_method;
            let prefix = if is_selected { " › " } else { "   " };
            let color = if is_selected { PRIMARY } else { DIM };
            let desc = method.description();

            queue!(
                stdout,
                Clear(ClearType::CurrentLine),
                SetForegroundColor(color)
            )?;

            if desc.is_empty() {
                // Exit option - no description
                queue!(
                    stdout,
                    Print(format!("{}{}. ", prefix, i + 1)),
                    SetForegroundColor(if is_selected { PRIMARY } else { Color::White }),
                    Print(method.label()),
                    ResetColor,
                    Print("\n")
                )?;
            } else {
                queue!(
                    stdout,
                    Print(format!("{}{}. ", prefix, i + 1)),
                    SetForegroundColor(if is_selected { PRIMARY } else { Color::White }),
                    Print(method.label()),
                    SetForegroundColor(DIM),
                    Print(format!(" · {}", desc)),
                    ResetColor,
                    Print("\n")
                )?;
            }
        }

        // Line 10: Empty
        queue!(stdout, Clear(ClearType::CurrentLine), Print("\n"))?;

        // Line 11: Hints
        queue!(
            stdout,
            Clear(ClearType::CurrentLine),
            SetForegroundColor(DIM),
            Print("↑↓ to select · Enter to confirm · Ctrl+C to exit"),
            ResetColor,
            Print("\n")
        )?;

        // Line 12: padding
        queue!(stdout, Clear(ClearType::CurrentLine), Print("\n"))?;

        Ok(())
    }

    fn render_waiting(&self, stdout: &mut std::io::Stdout) -> Result<()> {
        let version = env!("CARGO_PKG_VERSION");
        let breathing = SpinnerStyle::Breathing.frames();
        let spinner = breathing[(self.frame_count % breathing.len() as u64) as usize];

        // Build direct auth URL
        let direct_url = if let Some(ref code) = self.user_code {
            format!("{}/device?code={}", AUTH_BASE_URL, code)
        } else {
            format!("{}/device", AUTH_BASE_URL)
        };

        // Line 1: Welcome message
        queue!(
            stdout,
            Clear(ClearType::CurrentLine),
            SetForegroundColor(PRIMARY),
            Print("Welcome to Cortex CLI"),
            SetForegroundColor(DIM),
            Print(format!(" v{}", version)),
            ResetColor,
            Print("\n")
        )?;

        // Line 2: Empty
        queue!(stdout, Clear(ClearType::CurrentLine), Print("\n"))?;

        // Line 3: Mascot top
        queue!(
            stdout,
            Clear(ClearType::CurrentLine),
            SetForegroundColor(PRIMARY),
            Print(" ▄█▀▀▀▀█▄ "),
            ResetColor,
            Print("\n")
        )?;

        // Line 4: Mascot + Waiting message
        queue!(
            stdout,
            Clear(ClearType::CurrentLine),
            SetForegroundColor(PRIMARY),
            Print("██ ▌  ▐ ██  "),
            Print("Waiting for browser authentication  "),
            Print(spinner),
            ResetColor,
            Print("\n")
        )?;

        // Line 5: Mascot bottom
        queue!(
            stdout,
            Clear(ClearType::CurrentLine),
            SetForegroundColor(PRIMARY),
            Print(" █▄▄▄▄▄▄█ "),
            ResetColor,
            Print("\n")
        )?;

        // Line 6: Mascot legs
        queue!(
            stdout,
            Clear(ClearType::CurrentLine),
            SetForegroundColor(PRIMARY),
            Print("  █    █"),
            ResetColor,
            Print("\n")
        )?;

        // Line 7: Empty
        queue!(stdout, Clear(ClearType::CurrentLine), Print("\n"))?;

        // Line 8: Browser didn't open message
        queue!(
            stdout,
            Clear(ClearType::CurrentLine),
            SetForegroundColor(DIM),
            Print("Browser didn't open? Click the URL below "),
            Print(if self.copied_notification.is_some() {
                "(✓ Copied!)"
            } else {
                "(c to copy)"
            }),
            ResetColor,
            Print("\n")
        )?;

        // Line 9: Direct URL
        queue!(
            stdout,
            Clear(ClearType::CurrentLine),
            SetForegroundColor(CYAN),
            Print(&direct_url),
            ResetColor,
            Print("\n")
        )?;

        // Line 10: Empty
        queue!(stdout, Clear(ClearType::CurrentLine), Print("\n"))?;

        // Line 11: Hints
        queue!(
            stdout,
            Clear(ClearType::CurrentLine),
            SetForegroundColor(DIM),
            Print("Esc to go back · Ctrl+C to exit"),
            ResetColor,
            Print("\n")
        )?;

        // Line 12: padding
        queue!(stdout, Clear(ClearType::CurrentLine), Print("\n"))?;

        Ok(())
    }

    fn get_direct_url(&self) -> String {
        if let Some(ref code) = self.user_code {
            format!("{}/device?code={}", AUTH_BASE_URL, code)
        } else {
            format!("{}/device", AUTH_BASE_URL)
        }
    }

    fn handle_key(&mut self, key: KeyEvent) -> Option<LoginResult> {
        // Ctrl+C quits from anywhere
        if key.code == KeyCode::Char('c')
            && key
                .modifiers
                .contains(crossterm::event::KeyModifiers::CONTROL)
        {
            return Some(LoginResult::Exit);
        }

        match self.state {
            LoginState::SelectMethod => self.handle_select_method_key(key),
            LoginState::WaitingForAuth => self.handle_waiting_key(key),
            _ => None,
        }
    }

    fn handle_select_method_key(&mut self, key: KeyEvent) -> Option<LoginResult> {
        match key.code {
            KeyCode::Up | KeyCode::Char('k') => {
                if self.selected_method > 0 {
                    self.selected_method -= 1;
                }
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if self.selected_method < LoginMethod::all().len() - 1 {
                    self.selected_method += 1;
                }
            }
            KeyCode::Enter => {
                return self.select_method();
            }
            KeyCode::Char('1') => {
                self.selected_method = 0;
                return self.select_method();
            }
            KeyCode::Char('2') => {
                self.selected_method = 1;
                return self.select_method();
            }
            KeyCode::Char('3') => {
                self.selected_method = 2;
                return self.select_method();
            }
            KeyCode::Char('q') | KeyCode::Char('Q') | KeyCode::Esc => {
                return Some(LoginResult::Exit);
            }
            _ => {}
        }
        None
    }

    fn select_method(&mut self) -> Option<LoginResult> {
        match LoginMethod::all()[self.selected_method] {
            LoginMethod::CortexAccount => {
                self.start_device_code_flow();
                None
            }
            LoginMethod::ApiKey => Some(LoginResult::ContinueWithApiKey),
            LoginMethod::Exit => Some(LoginResult::Exit),
        }
    }

    fn handle_waiting_key(&mut self, key: KeyEvent) -> Option<LoginResult> {
        match key.code {
            KeyCode::Esc => {
                self.state = LoginState::SelectMethod;
                self.error_message = None;
                self.async_rx = None;
            }
            KeyCode::Char('c') | KeyCode::Char('C') => {
                // Copy URL to clipboard
                let url = self.get_direct_url();
                if let Ok(mut clipboard) = arboard::Clipboard::new() {
                    let _ = clipboard.set_text(&url);
                    self.copied_notification = Some(Instant::now());
                }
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

    fn create_async_channel(&mut self) -> mpsc::Sender<AsyncMessage> {
        let (tx, rx) = mpsc::channel(16);
        self.async_rx = Some(rx);
        tx
    }

    fn process_async_messages(&mut self) {
        let messages: Vec<AsyncMessage> = if let Some(ref mut rx) = self.async_rx {
            let mut msgs = Vec::new();
            while let Ok(msg) = rx.try_recv() {
                msgs.push(msg);
            }
            msgs
        } else {
            Vec::new()
        };

        for msg in messages {
            match msg {
                AsyncMessage::DeviceCodeReceived {
                    user_code,
                    device_code,
                    verification_uri: _,
                } => {
                    let auth_url = format!("{}/device", AUTH_BASE_URL);
                    self.user_code = Some(user_code.clone());
                    self.verification_uri = Some(auth_url.clone());

                    // Open browser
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
                    self.state = LoginState::SelectMethod;
                    self.error_message = Some(e);
                }
                AsyncMessage::TokenReceived => {
                    self.state = LoginState::Success;
                }
                AsyncMessage::TokenError(e) => {
                    self.state = LoginState::SelectMethod;
                    self.error_message = Some(e);
                }
            }
        }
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

fn init_panic_hook() {
    let original_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic_info| {
        let _ = crossterm::terminal::disable_raw_mode();
        let _ = execute!(std::io::stdout(), cursor::Show);
        original_hook(panic_info);
    }));
}
