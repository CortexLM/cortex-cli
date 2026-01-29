//! Terminal PTY module for Cortex Desktop
//!
//! Provides pseudo-terminal (PTY) support for running shell processes.
//! Uses portable-pty for cross-platform support.
//!
//! Performance optimizations:
//! - Uses parking_lot::Mutex for faster locking
//! - Buffered I/O with BufReader/BufWriter for reduced syscalls
//! - Batched output events (16ms intervals) to reduce IPC overhead
//! - Output throttling for fast-scrolling content

use std::collections::HashMap;
use std::io::{BufReader, BufWriter, Read, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use portable_pty::{CommandBuilder, MasterPty, PtyPair, PtySize, native_pty_system};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};
use tracing::{error, info, warn};
use uuid::Uuid;

/// Output batching interval in milliseconds (60fps = ~16ms)
const OUTPUT_BATCH_INTERVAL_MS: u64 = 16;

/// Maximum output buffer size before forced flush (4KB chunks)
const OUTPUT_BUFFER_MAX_SIZE: usize = 4096;

/// Read buffer size for PTY output
const PTY_READ_BUFFER_SIZE: usize = 8192;

/// Maximum pending bytes before pausing output (100KB - matches VS Code's HighWatermarkChars)
/// Lower value prevents excessive buffering that causes TUI rendering issues
const FLOW_CONTROL_MAX_PENDING: usize = 100_000;

/// Bytes threshold before expecting acknowledgment (5KB - matches VS Code's LowWatermarkChars)
const FLOW_CONTROL_ACK_THRESHOLD: usize = 5_000;

/// Flow controller for terminal output backpressure
///
/// Prevents the terminal from being overwhelmed by fast output
/// by tracking pending bytes and pausing output when threshold is exceeded.
struct FlowController {
    pending_bytes: AtomicUsize,
    max_pending: usize,
    ack_threshold: usize,
}

impl FlowController {
    fn new() -> Self {
        Self {
            pending_bytes: AtomicUsize::new(0),
            max_pending: FLOW_CONTROL_MAX_PENDING,
            ack_threshold: FLOW_CONTROL_ACK_THRESHOLD,
        }
    }

    /// Check if output should be paused due to backpressure
    fn should_pause(&self) -> bool {
        self.pending_bytes.load(Ordering::Relaxed) > self.max_pending
    }

    /// Add bytes to pending count when output is sent
    fn add_pending(&self, bytes: usize) {
        self.pending_bytes.fetch_add(bytes, Ordering::Relaxed);
    }

    /// Acknowledge bytes have been processed by frontend
    fn acknowledge(&self, bytes: usize) {
        // Use saturating subtraction to prevent underflow
        let current = self.pending_bytes.load(Ordering::Relaxed);
        let new_value = current.saturating_sub(bytes);
        self.pending_bytes.store(new_value, Ordering::Relaxed);
    }

    /// Get current pending bytes count
    fn pending(&self) -> usize {
        self.pending_bytes.load(Ordering::Relaxed)
    }
}

/// Terminal state stored in Tauri app state
#[derive(Clone)]
pub struct TerminalState {
    terminals: Arc<Mutex<HashMap<String, TerminalInstance>>>,
}

impl TerminalState {
    pub fn new() -> Self {
        Self {
            terminals: Arc::new(Mutex::new(HashMap::new())),
        }
    }
}

/// Information about a terminal
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TerminalInfo {
    pub id: String,
    pub name: String,
    pub cwd: String,
    pub shell: String,
    pub cols: u16,
    pub rows: u16,
    pub status: String,
    pub created_at: i64,
    pub last_command: Option<String>,
    pub last_exit_code: Option<i32>,
    pub command_running: bool,
}

/// Terminal output event sent to frontend
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TerminalOutput {
    pub terminal_id: String,
    pub data: String,
}

/// Terminal status event sent to frontend
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TerminalStatus {
    pub terminal_id: String,
    pub status: String,
    pub exit_code: Option<i32>,
}

/// Options for creating a terminal
#[derive(Debug, Clone, Deserialize)]
pub struct CreateTerminalOptions {
    pub name: Option<String>,
    pub cwd: Option<String>,
    pub shell: Option<String>,
    pub env: Option<HashMap<String, String>>,
    pub cols: Option<u16>,
    pub rows: Option<u16>,
    /// Whether to inject shell integration scripts (defaults to true)
    #[serde(default)]
    pub shell_integration: Option<bool>,
}

// ===== Shell Integration Scripts =====
// Embedded shell integration scripts for automatic OSC 633 sequence support

/// Bash shell integration script
const SHELL_INTEGRATION_BASH: &str = include_str!("resources/shell-integration-bash.sh");

/// Zsh shell integration script
const SHELL_INTEGRATION_ZSH: &str = include_str!("resources/shell-integration-zsh.sh");

/// Fish shell integration script
const SHELL_INTEGRATION_FISH: &str = include_str!("resources/shell-integration-fish.fish");

/// PowerShell shell integration script
const SHELL_INTEGRATION_PWSH: &str = include_str!("resources/shell-integration-pwsh.ps1");

/// Inject shell integration script into a terminal
///
/// Sends the appropriate shell integration script to the terminal based on the shell type.
/// The script is sourced/executed to enable OSC 633 sequence reporting.
fn inject_shell_integration(
    shell: &str,
    writer: &Arc<Mutex<BufWriter<Box<dyn Write + Send>>>>,
) -> Result<(), String> {
    let shell_lower = shell.to_lowercase();

    // Determine the injection command based on shell type
    let injection = if shell_lower.contains("bash") {
        // For bash, we source the script inline using eval
        format!("eval '{}'\n", SHELL_INTEGRATION_BASH.replace('\'', "'\\''"))
    } else if shell_lower.contains("zsh") {
        // For zsh, we source the script inline using eval
        format!("eval '{}'\n", SHELL_INTEGRATION_ZSH.replace('\'', "'\\''"))
    } else if shell_lower.contains("fish") {
        // For fish, we use source with a process substitution-like approach
        // Fish doesn't support eval the same way, so we write directly
        format!("{}\n", SHELL_INTEGRATION_FISH)
    } else if shell_lower.contains("pwsh") || shell_lower.contains("powershell") {
        // PowerShell shell integration is injected via command line arguments at launch
        // (like VS Code does) to avoid the script being echoed to the terminal
        return Ok(());
    } else {
        // Unknown shell, skip injection
        return Ok(());
    };

    // Write the injection to the terminal
    let mut writer_guard = writer.lock();
    writer_guard
        .write_all(injection.as_bytes())
        .map_err(|e| format!("Failed to inject shell integration: {}", e))?;
    writer_guard
        .flush()
        .map_err(|e| format!("Failed to flush shell integration: {}", e))?;

    info!("Shell integration injected for shell: {}", shell);
    Ok(())
}

/// Options for updating a terminal
#[derive(Debug, Clone, Deserialize)]
pub struct UpdateTerminalOptions {
    pub cwd: Option<String>,
    pub last_command: Option<String>,
    pub last_exit_code: Option<i32>,
    pub command_running: Option<bool>,
}

/// Output batcher for throttling terminal output events
struct OutputBatcher {
    buffer: String,
    last_flush: Instant,
    terminal_id: String,
    app_handle: AppHandle,
    flow_controller: Option<Arc<FlowController>>,
}

impl OutputBatcher {
    fn new(terminal_id: String, app_handle: AppHandle) -> Self {
        Self {
            buffer: String::with_capacity(OUTPUT_BUFFER_MAX_SIZE),
            last_flush: Instant::now(),
            terminal_id,
            app_handle,
            flow_controller: None,
        }
    }

    fn with_flow_controller(mut self, flow_controller: Arc<FlowController>) -> Self {
        self.flow_controller = Some(flow_controller);
        self
    }

    /// Add data to the buffer and flush if needed
    fn push(&mut self, data: &str) {
        self.buffer.push_str(data);

        // For TUI apps: flush immediately for any output to ensure real-time display
        // This is critical for interactive TUI applications like htop, vim, claude-tui
        // The small IPC overhead is worth the responsiveness gain
        self.flush();
    }

    /// Force flush the buffer
    fn flush(&mut self) {
        if self.buffer.is_empty() {
            return;
        }

        let data = std::mem::take(&mut self.buffer);
        let data_len = data.len();

        let output = TerminalOutput {
            terminal_id: self.terminal_id.clone(),
            data,
        };

        if let Err(e) = self.app_handle.emit("terminal:output", &output) {
            warn!("Failed to emit terminal output: {}", e);
        } else {
            // Track pending bytes for flow control
            if let Some(ref fc) = self.flow_controller {
                fc.add_pending(data_len);
            }
        }

        self.last_flush = Instant::now();
        self.buffer.reserve(OUTPUT_BUFFER_MAX_SIZE);
    }
}

/// Internal terminal instance with PTY
struct TerminalInstance {
    info: TerminalInfo,
    writer: Arc<Mutex<BufWriter<Box<dyn Write + Send>>>>,
    master: Arc<Mutex<Box<dyn MasterPty + Send>>>,
    _reader_handle: thread::JoinHandle<()>,
    running: Arc<AtomicBool>,
    flow_controller: Arc<FlowController>,
    /// Process ID for cleanup on close
    child_pid: Option<u32>,
}

impl TerminalState {
    /// Get the default shell for the current platform
    fn get_default_shell() -> String {
        #[cfg(target_os = "windows")]
        {
            // Try PowerShell first, fall back to cmd.exe
            if std::env::var("COMSPEC").is_ok() {
                // Check if PowerShell exists
                let pwsh_paths = [
                    "C:\\Program Files\\PowerShell\\7\\pwsh.exe",
                    "C:\\Windows\\System32\\WindowsPowerShell\\v1.0\\powershell.exe",
                ];
                for path in pwsh_paths {
                    if std::path::Path::new(path).exists() {
                        return path.to_string();
                    }
                }
            }
            std::env::var("COMSPEC").unwrap_or_else(|_| "cmd.exe".to_string())
        }

        #[cfg(target_os = "macos")]
        {
            std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".to_string())
        }

        #[cfg(target_os = "linux")]
        {
            std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string())
        }

        #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
        {
            std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".to_string())
        }
    }

    /// Get the default working directory
    fn get_default_cwd() -> String {
        std::env::current_dir()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| {
                dirs::home_dir()
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_else(|| ".".to_string())
            })
    }

    /// Create a new terminal
    pub fn create_terminal(
        &self,
        app_handle: &AppHandle,
        options: CreateTerminalOptions,
    ) -> Result<TerminalInfo, String> {
        let terminal_id = Uuid::new_v4().to_string();
        let shell = options.shell.unwrap_or_else(Self::get_default_shell);
        let cwd = options.cwd.unwrap_or_else(Self::get_default_cwd);
        let name = options.name.unwrap_or_else(|| {
            format!("Terminal {}", terminal_id.split('-').next().unwrap_or("1"))
        });
        let cols = options.cols.unwrap_or(120);
        let rows = options.rows.unwrap_or(30);

        // Create PTY
        let pty_system = native_pty_system();
        let pair: PtyPair = pty_system
            .openpty(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| format!("Failed to open PTY: {}", e))?;

        // Build command - for PowerShell, inject shell integration via command line args (like VS Code)
        let shell_lower = shell.to_lowercase();
        let should_inject = options.shell_integration.unwrap_or(true);
        let is_powershell = shell_lower.contains("pwsh") || shell_lower.contains("powershell");

        let mut cmd = if is_powershell && should_inject {
            // For PowerShell: use -NoExit -Command to source the integration script
            // This avoids the script being echoed to the terminal (like VS Code does)
            let mut c = CommandBuilder::new(&shell);
            c.arg("-NoLogo");
            c.arg("-NoExit");
            c.arg("-Command");
            // Inline the shell integration script as a command
            // Using try/catch to suppress errors silently
            let script = SHELL_INTEGRATION_PWSH
                .lines()
                .filter(|l| !l.trim().starts_with('#') && !l.trim().is_empty())
                .collect::<Vec<_>>()
                .join("; ");
            c.arg(format!("try {{ {} }} catch {{}}", script));
            c
        } else {
            CommandBuilder::new(&shell)
        };

        // Set working directory
        cmd.cwd(&cwd);

        // Add environment variables (with security filtering)
        // These env vars can be used for code injection attacks
        const DANGEROUS_ENV_VARS: &[&str] = &[
            "LD_PRELOAD",
            "LD_LIBRARY_PATH",
            "LD_AUDIT",
            "LD_DEBUG",
            "DYLD_INSERT_LIBRARIES",
            "DYLD_LIBRARY_PATH",
            "DYLD_FRAMEWORK_PATH",
            "PYTHONPATH",
            "PYTHONSTARTUP",
            "NODE_OPTIONS",
            "ELECTRON_RUN_AS_NODE",
            "BASH_ENV",
            "ENV",
            "ZDOTDIR",
        ];

        if let Some(env) = &options.env {
            for (key, value) in env {
                let key_upper = key.to_uppercase();
                if DANGEROUS_ENV_VARS
                    .iter()
                    .any(|&blocked| key_upper == blocked)
                {
                    tracing::warn!("Blocked potentially dangerous env var: {}", key);
                    continue;
                }
                cmd.env(key, value);
            }
        }

        // Set common terminal environment variables
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");
        cmd.env("TERM_PROGRAM", "CortexDesktop");
        cmd.env("TERM_PROGRAM_VERSION", env!("CARGO_PKG_VERSION"));

        #[cfg(target_os = "windows")]
        {
            // Force UTF-8 on Windows
            cmd.env("PYTHONIOENCODING", "utf-8");
        }

        // Spawn the child process
        let child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|e| format!("Failed to spawn shell process: {}", e))?;

        // Store PID for cleanup on close
        let child_pid = child.process_id();

        info!(
            "Terminal {} created with shell: {}, cwd: {}, pid: {:?}",
            terminal_id, shell, cwd, child_pid
        );

        // Store the master PTY for resize operations
        let master_pty = pair.master;

        // Get writer from master with buffering
        let raw_writer = master_pty
            .take_writer()
            .map_err(|e| format!("Failed to get PTY writer: {}", e))?;
        let writer = Arc::new(Mutex::new(BufWriter::with_capacity(
            OUTPUT_BUFFER_MAX_SIZE,
            raw_writer,
        )));

        // Get reader from master with buffering
        let raw_reader = master_pty
            .try_clone_reader()
            .map_err(|e| format!("Failed to get PTY reader: {}", e))?;
        let mut reader = BufReader::with_capacity(PTY_READ_BUFFER_SIZE, raw_reader);

        // Wrap master PTY in Arc<Mutex<>> for thread-safe resize access
        let master = Arc::new(Mutex::new(master_pty));

        // Create terminal info
        let info = TerminalInfo {
            id: terminal_id.clone(),
            name,
            cwd,
            shell,
            cols,
            rows,
            status: "running".to_string(),
            created_at: chrono::Utc::now().timestamp_millis(),
            last_command: None,
            last_exit_code: None,
            command_running: false,
        };

        // Emit terminal created event
        let _ = app_handle.emit("terminal:created", &info);

        // Create running flag using AtomicBool for lock-free checking
        let running = Arc::new(AtomicBool::new(true));
        let running_clone = running.clone();

        // Create flow controller for backpressure management
        let flow_controller = Arc::new(FlowController::new());
        let flow_controller_clone = flow_controller.clone();

        // Spawn reader thread with batched output
        let app_handle_clone = app_handle.clone();
        let terminal_id_clone = terminal_id.clone();

        let reader_handle = thread::spawn(move || {
            let mut child = child;
            let mut buf = [0u8; PTY_READ_BUFFER_SIZE];
            let mut leftover = Vec::new();
            let mut batcher =
                OutputBatcher::new(terminal_id_clone.clone(), app_handle_clone.clone())
                    .with_flow_controller(flow_controller_clone.clone());

            loop {
                // Check if we should stop (lock-free read)
                if !running_clone.load(Ordering::Relaxed) {
                    if !leftover.is_empty() {
                        let data = String::from_utf8_lossy(&leftover);
                        batcher.push(&data);
                    }
                    batcher.flush();
                    break;
                }

                // Check for backpressure - wait if too many pending bytes
                // Use minimal sleep to avoid blocking TUI apps
                if flow_controller_clone.should_pause() {
                    thread::sleep(Duration::from_millis(1));
                    continue;
                }

                match reader.read(&mut buf) {
                    Ok(0) => {
                        // EOF - process ended
                        if !leftover.is_empty() {
                            let data = String::from_utf8_lossy(&leftover);
                            batcher.push(&data);
                        }
                        batcher.flush();
                        break;
                    }
                    Ok(n) => {
                        leftover.extend_from_slice(&buf[..n]);

                        // Process available valid UTF-8
                        match std::str::from_utf8(&leftover) {
                            Ok(s) => {
                                batcher.push(s);
                                leftover.clear();
                            }
                            Err(e) => {
                                let valid_up_to = e.valid_up_to();
                                if valid_up_to > 0 {
                                    let s = unsafe {
                                        std::str::from_utf8_unchecked(&leftover[..valid_up_to])
                                    };
                                    batcher.push(s);
                                }

                                if let Some(error_len) = e.error_len() {
                                    // Skip truly invalid sequence
                                    let s = String::from_utf8_lossy(
                                        &leftover[valid_up_to..valid_up_to + error_len],
                                    );
                                    batcher.push(&s);
                                    leftover = leftover[valid_up_to + error_len..].to_vec();
                                } else {
                                    // Keep incomplete sequence for next read
                                    leftover = leftover[valid_up_to..].to_vec();
                                }
                            }
                        }
                    }
                    Err(e) => {
                        // Check if it's a would-block error (non-blocking read)
                        if e.kind() != std::io::ErrorKind::WouldBlock {
                            error!("Error reading from PTY: {}", e);
                            batcher.flush();
                            break;
                        }
                        // On WouldBlock, flush any pending output and sleep briefly
                        batcher.flush();
                        thread::sleep(Duration::from_millis(1));
                    }
                }
            }

            // Try to get exit status
            let exit_code = match child.wait() {
                Ok(status) => status.exit_code() as i32,
                Err(_) => -1,
            };

            let status_event = TerminalStatus {
                terminal_id: terminal_id_clone.clone(),
                status: "exited".to_string(),
                exit_code: Some(exit_code),
            };

            info!(
                "Terminal {} exited with code: {}",
                terminal_id_clone, exit_code
            );

            let _ = app_handle_clone.emit("terminal:status", &status_event);
        });

        // Store terminal instance
        let writer_clone = writer.clone();
        let shell_for_injection = info.shell.clone();
        let should_inject = options.shell_integration.unwrap_or(true);

        let instance = TerminalInstance {
            info: info.clone(),
            writer,
            master,
            _reader_handle: reader_handle,
            running,
            flow_controller,
            child_pid,
        };

        {
            let mut terminals = self.terminals.lock();
            terminals.insert(terminal_id, instance);
        }

        // Inject shell integration scripts if enabled
        // This is done after the terminal is stored to ensure the reader thread is running
        // and can receive the output from the injection
        if should_inject {
            // Small delay to allow the shell to initialize
            std::thread::sleep(Duration::from_millis(100));

            if let Err(e) = inject_shell_integration(&shell_for_injection, &writer_clone) {
                warn!("Failed to inject shell integration: {}", e);
                // Don't fail terminal creation if injection fails
            }
        }

        Ok(info)
    }

    /// Write data to a terminal
    pub fn write_terminal(&self, terminal_id: &str, data: &str) -> Result<(), String> {
        let terminals = self.terminals.lock();

        let terminal = terminals
            .get(terminal_id)
            .ok_or_else(|| format!("Terminal {} not found", terminal_id))?;

        let mut writer = terminal.writer.lock();

        writer
            .write_all(data.as_bytes())
            .map_err(|e| format!("Failed to write to terminal: {}", e))?;

        writer
            .flush()
            .map_err(|e| format!("Failed to flush terminal: {}", e))?;

        Ok(())
    }

    /// Update terminal information
    pub fn update_terminal(
        &self,
        terminal_id: &str,
        options: UpdateTerminalOptions,
    ) -> Result<TerminalInfo, String> {
        let mut terminals = self.terminals.lock();

        let terminal = terminals
            .get_mut(terminal_id)
            .ok_or_else(|| format!("Terminal {} not found", terminal_id))?;

        if let Some(cwd) = options.cwd {
            terminal.info.cwd = cwd;
        }

        if let Some(last_command) = options.last_command {
            terminal.info.last_command = Some(last_command);
        }

        if let Some(last_exit_code) = options.last_exit_code {
            terminal.info.last_exit_code = Some(last_exit_code);
        }

        if let Some(command_running) = options.command_running {
            terminal.info.command_running = command_running;
        }

        Ok(terminal.info.clone())
    }

    /// Resize a terminal
    pub fn resize_terminal(&self, terminal_id: &str, cols: u16, rows: u16) -> Result<(), String> {
        let mut terminals = self.terminals.lock();

        let terminal = terminals
            .get_mut(terminal_id)
            .ok_or_else(|| format!("Terminal {} not found", terminal_id))?;

        // Update stored dimensions
        terminal.info.cols = cols;
        terminal.info.rows = rows;

        // Actually resize the PTY
        let master = terminal.master.lock();
        master
            .resize(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| format!("Failed to resize PTY: {}", e))?;

        info!("Terminal {} resized to {}x{}", terminal_id, cols, rows);

        Ok(())
    }

    /// Close a terminal
    pub fn close_terminal(&self, app_handle: &AppHandle, terminal_id: &str) -> Result<(), String> {
        let mut terminals = self.terminals.lock();

        if let Some(terminal) = terminals.remove(terminal_id) {
            // Set running to false to stop the reader thread (lock-free write)
            terminal.running.store(false, Ordering::Relaxed);

            // Kill the child process if we have its PID
            if let Some(pid) = terminal.child_pid {
                info!("Killing terminal {} process (PID: {})", terminal_id, pid);
                if let Err(e) = kill_process_tree(pid) {
                    warn!("Failed to kill terminal process {}: {}", pid, e);
                }
            }

            // Emit closed event
            let status_event = TerminalStatus {
                terminal_id: terminal_id.to_string(),
                status: "closed".to_string(),
                exit_code: None,
            };
            let _ = app_handle.emit("terminal:status", &status_event);

            info!("Terminal {} closed", terminal_id);
            Ok(())
        } else {
            Err(format!("Terminal {} not found", terminal_id))
        }
    }

    /// List all terminals
    pub fn list_terminals(&self) -> Result<Vec<TerminalInfo>, String> {
        let terminals = self.terminals.lock();
        Ok(terminals.values().map(|t| t.info.clone()).collect())
    }

    /// Get info for a specific terminal
    pub fn get_terminal(&self, terminal_id: &str) -> Result<Option<TerminalInfo>, String> {
        let terminals = self.terminals.lock();
        Ok(terminals.get(terminal_id).map(|t| t.info.clone()))
    }

    /// Send interrupt signal (Ctrl+C) to terminal
    pub fn send_interrupt(&self, terminal_id: &str) -> Result<(), String> {
        // Send Ctrl+C character (0x03)
        self.write_terminal(terminal_id, "\x03")
    }

    /// Send EOF signal (Ctrl+D) to terminal
    pub fn send_eof(&self, terminal_id: &str) -> Result<(), String> {
        // Send Ctrl+D character (0x04)
        self.write_terminal(terminal_id, "\x04")
    }

    /// Acknowledge processed bytes for flow control
    ///
    /// The frontend should call this after processing terminal output
    /// to release backpressure and allow more output to flow.
    pub fn acknowledge_output(&self, terminal_id: &str, bytes: usize) -> Result<(), String> {
        let terminals = self.terminals.lock();

        let terminal = terminals
            .get(terminal_id)
            .ok_or_else(|| format!("Terminal {} not found", terminal_id))?;

        terminal.flow_controller.acknowledge(bytes);

        Ok(())
    }

    /// Close all terminals
    pub fn close_all(&self, app_handle: &AppHandle) -> Result<(), String> {
        let terminal_ids: Vec<String> = {
            let terminals = self.terminals.lock();
            terminals.keys().cloned().collect()
        };

        for id in terminal_ids {
            let _ = self.close_terminal(app_handle, &id);
        }

        Ok(())
    }
}

// ===== Tauri Commands =====

#[tauri::command]
pub async fn terminal_create(
    app: AppHandle,
    options: Option<CreateTerminalOptions>,
) -> Result<TerminalInfo, String> {
    let state = app.state::<TerminalState>();
    state.create_terminal(
        &app,
        options.unwrap_or(CreateTerminalOptions {
            name: None,
            cwd: None,
            shell: None,
            env: None,
            cols: None,
            rows: None,
            shell_integration: None, // Default to enabled via Option::unwrap_or(true)
        }),
    )
}

#[tauri::command]
pub async fn terminal_write(
    app: AppHandle,
    terminal_id: String,
    data: String,
) -> Result<(), String> {
    let state = app.state::<TerminalState>();
    state.write_terminal(&terminal_id, &data)
}

#[tauri::command]
pub async fn terminal_update(
    app: AppHandle,
    terminal_id: String,
    options: UpdateTerminalOptions,
) -> Result<TerminalInfo, String> {
    let state = app.state::<TerminalState>();
    state.update_terminal(&terminal_id, options)
}

#[tauri::command]
pub async fn terminal_resize(
    app: AppHandle,
    terminal_id: String,
    cols: u16,
    rows: u16,
) -> Result<(), String> {
    let state = app.state::<TerminalState>();
    state.resize_terminal(&terminal_id, cols, rows)
}

#[tauri::command]
pub async fn terminal_close(app: AppHandle, terminal_id: String) -> Result<(), String> {
    let state = app.state::<TerminalState>();
    state.close_terminal(&app, &terminal_id)
}

#[tauri::command]
pub async fn terminal_list(app: AppHandle) -> Result<Vec<TerminalInfo>, String> {
    let state = app.state::<TerminalState>();
    state.list_terminals()
}

#[tauri::command]
pub async fn terminal_get(
    app: AppHandle,
    terminal_id: String,
) -> Result<Option<TerminalInfo>, String> {
    let state = app.state::<TerminalState>();
    state.get_terminal(&terminal_id)
}

#[tauri::command]
pub async fn terminal_send_interrupt(app: AppHandle, terminal_id: String) -> Result<(), String> {
    let state = app.state::<TerminalState>();
    state.send_interrupt(&terminal_id)
}

#[tauri::command]
pub async fn terminal_send_eof(app: AppHandle, terminal_id: String) -> Result<(), String> {
    let state = app.state::<TerminalState>();
    state.send_eof(&terminal_id)
}

#[tauri::command]
pub async fn terminal_ack(app: AppHandle, terminal_id: String, bytes: usize) -> Result<(), String> {
    let state = app.state::<TerminalState>();
    state.acknowledge_output(&terminal_id, bytes)
}

#[tauri::command]
pub async fn terminal_close_all(app: AppHandle) -> Result<(), String> {
    let state = app.state::<TerminalState>();
    state.close_all(&app)
}

#[tauri::command]
pub async fn terminal_get_default_shell() -> String {
    TerminalState::get_default_shell()
}

/// Detect available shells on the system for terminal profiles
#[tauri::command]
pub async fn terminal_detect_shells() -> Result<Vec<String>, String> {
    let mut shells = Vec::new();

    #[cfg(target_os = "windows")]
    {
        use std::path::Path;

        // Windows shell paths to check
        let potential_shells = [
            // Command Prompt
            "C:\\Windows\\System32\\cmd.exe",
            // Windows PowerShell
            "C:\\Windows\\System32\\WindowsPowerShell\\v1.0\\powershell.exe",
            // PowerShell Core (various locations)
            "C:\\Program Files\\PowerShell\\7\\pwsh.exe",
            "C:\\Program Files\\PowerShell\\7-preview\\pwsh.exe",
            // Git Bash
            "C:\\Program Files\\Git\\bin\\bash.exe",
            "C:\\Program Files\\Git\\usr\\bin\\bash.exe",
            "C:\\Program Files (x86)\\Git\\bin\\bash.exe",
            // Cygwin
            "C:\\cygwin64\\bin\\bash.exe",
            "C:\\cygwin\\bin\\bash.exe",
            // MSYS2
            "C:\\msys64\\usr\\bin\\bash.exe",
            // Nushell
            "C:\\Program Files\\nu\\bin\\nu.exe",
        ];

        for shell in potential_shells {
            if Path::new(shell).exists() {
                shells.push(shell.to_string());
            }
        }

        // Check for user-installed PowerShell Core via scoop or other package managers
        if let Ok(home) = std::env::var("USERPROFILE") {
            let scoop_pwsh = format!("{}\\scoop\\apps\\pwsh\\current\\pwsh.exe", home);
            if Path::new(&scoop_pwsh).exists() {
                shells.push(scoop_pwsh);
            }
        }

        // Add WSL shells
        if let Ok(wsl_shells) = crate::wsl::WSLManager::detect_distributions() {
            for distro in wsl_shells.distros {
                // Add wsl.exe command for each distro
                shells.push(format!("wsl.exe -d {}", distro.name));
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        use std::path::Path;

        let potential_shells = [
            "/bin/bash",
            "/bin/zsh",
            "/bin/sh",
            "/usr/bin/bash",
            "/usr/bin/zsh",
            "/usr/local/bin/bash",
            "/usr/local/bin/zsh",
            "/usr/local/bin/fish",
            "/opt/homebrew/bin/bash",
            "/opt/homebrew/bin/zsh",
            "/opt/homebrew/bin/fish",
            "/opt/homebrew/bin/nu",
        ];

        for shell in potential_shells {
            if Path::new(shell).exists() {
                shells.push(shell.to_string());
            }
        }
    }

    #[cfg(target_os = "linux")]
    {
        use std::path::Path;

        let potential_shells = [
            "/bin/bash",
            "/bin/zsh",
            "/bin/sh",
            "/bin/fish",
            "/usr/bin/bash",
            "/usr/bin/zsh",
            "/usr/bin/fish",
            "/usr/local/bin/bash",
            "/usr/local/bin/zsh",
            "/usr/local/bin/fish",
            "/usr/bin/nu",
            "/usr/local/bin/nu",
        ];

        for shell in potential_shells {
            if Path::new(shell).exists() {
                shells.push(shell.to_string());
            }
        }
    }

    // Also add the default shell if not already in the list
    let default_shell = TerminalState::get_default_shell();
    if !shells.contains(&default_shell) {
        shells.insert(0, default_shell);
    }

    Ok(shells)
}

/// Check if a path exists on the filesystem
#[tauri::command]
pub async fn path_exists(path: String) -> Result<bool, String> {
    Ok(std::path::Path::new(&path).exists())
}

// ===== Port Process Management =====

/// Information about a process using a network port
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortProcess {
    pub port: u16,
    pub pid: u32,
    #[serde(rename = "processName")]
    pub process_name: String,
    pub command: String,
    pub user: String,
    pub protocol: String,
    #[serde(rename = "localAddress")]
    pub local_address: Option<String>,
    pub state: Option<String>,
}

/// Get process information for a specific port
#[tauri::command]
pub async fn get_process_on_port(port: u16) -> Result<Option<PortProcess>, String> {
    #[cfg(target_os = "windows")]
    {
        get_process_on_port_windows(port)
    }

    #[cfg(target_os = "linux")]
    {
        get_process_on_port_unix(port, "linux")
    }

    #[cfg(target_os = "macos")]
    {
        get_process_on_port_unix(port, "macos")
    }
}

/// Kill a process on a specific port
#[tauri::command]
pub async fn kill_process_on_port(port: u16) -> Result<bool, String> {
    let process = get_process_on_port(port).await?;

    match process {
        Some(p) => {
            kill_process_by_pid(p.pid)?;
            info!(
                "Killed process {} (PID: {}) on port {}",
                p.process_name, p.pid, port
            );
            Ok(true)
        }
        None => Err(format!("No process found on port {}", port)),
    }
}

/// List all listening network ports
#[tauri::command]
pub async fn list_listening_ports() -> Result<Vec<PortProcess>, String> {
    #[cfg(target_os = "windows")]
    {
        list_listening_ports_windows()
    }

    #[cfg(target_os = "linux")]
    {
        list_listening_ports_unix("linux")
    }

    #[cfg(target_os = "macos")]
    {
        list_listening_ports_unix("macos")
    }
}

// ===== Platform-Specific Implementations =====

#[cfg(target_os = "windows")]
fn get_process_on_port_windows(port: u16) -> Result<Option<PortProcess>, String> {
    // Use netstat to find the process
    let output = crate::process_utils::command("netstat")
        .args(["-ano", "-p", "TCP"])
        .output()
        .map_err(|e| format!("Failed to run netstat: {}", e))?;

    let stdout = String::from_utf8_lossy(&output.stdout);

    for line in stdout.lines() {
        if line.contains(&format!(":{}", port))
            && (line.contains("LISTENING") || line.contains("ESTABLISHED"))
        {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 5 {
                let local_addr = parts[1];
                // Check if this is the port we're looking for
                if let Some(port_str) = local_addr.split(':').last() {
                    if port_str.parse::<u16>().unwrap_or(0) == port {
                        let pid: u32 = parts[4].parse().unwrap_or(0);
                        if pid == 0 {
                            continue;
                        }

                        let (process_name, command, user) = get_process_info_windows(pid);

                        return Ok(Some(PortProcess {
                            port,
                            pid,
                            process_name,
                            command,
                            user,
                            protocol: "tcp".to_string(),
                            local_address: Some(local_addr.to_string()),
                            state: parts.get(3).map(|s| s.to_string()),
                        }));
                    }
                }
            }
        }
    }

    // Also check UDP
    let output = crate::process_utils::command("netstat")
        .args(["-ano", "-p", "UDP"])
        .output()
        .map_err(|e| format!("Failed to run netstat: {}", e))?;

    let stdout = String::from_utf8_lossy(&output.stdout);

    for line in stdout.lines() {
        if line.contains(&format!(":{}", port)) {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 4 {
                let local_addr = parts[1];
                if let Some(port_str) = local_addr.split(':').last() {
                    if port_str.parse::<u16>().unwrap_or(0) == port {
                        let pid: u32 = parts[3].parse().unwrap_or(0);
                        if pid == 0 {
                            continue;
                        }

                        let (process_name, command, user) = get_process_info_windows(pid);

                        return Ok(Some(PortProcess {
                            port,
                            pid,
                            process_name,
                            command,
                            user,
                            protocol: "udp".to_string(),
                            local_address: Some(local_addr.to_string()),
                            state: None,
                        }));
                    }
                }
            }
        }
    }

    Ok(None)
}

#[cfg(target_os = "windows")]
fn get_process_info_windows(pid: u32) -> (String, String, String) {
    use std::process::Command;

    // Get process name using tasklist
    let output = crate::process_utils::command("tasklist")
        .args(["/FI", &format!("PID eq {}", pid), "/FO", "CSV", "/NH"])
        .output();

    let (process_name, command) = match output {
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            let line = stdout.lines().next().unwrap_or("");
            let parts: Vec<&str> = line.split(',').collect();
            if parts.len() >= 1 {
                let name = parts[0].trim_matches('"').to_string();
                (name.clone(), name)
            } else {
                ("Unknown".to_string(), "Unknown".to_string())
            }
        }
        Err(_) => ("Unknown".to_string(), "Unknown".to_string()),
    };

    // Try to get command line using wmic
    let cmd_output = crate::process_utils::command("wmic")
        .args([
            "process",
            "where",
            &format!("ProcessId={}", pid),
            "get",
            "CommandLine",
            "/VALUE",
        ])
        .output();

    let full_command = match cmd_output {
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            stdout
                .lines()
                .find(|l| l.starts_with("CommandLine="))
                .map(|l| l.trim_start_matches("CommandLine=").to_string())
                .unwrap_or(command.clone())
        }
        Err(_) => command.clone(),
    };

    (
        process_name,
        full_command,
        std::env::var("USERNAME").unwrap_or_else(|_| "Unknown".to_string()),
    )
}

#[cfg(target_os = "windows")]
fn list_listening_ports_windows() -> Result<Vec<PortProcess>, String> {
    use std::collections::HashMap;
    use std::process::Command;

    let mut processes: Vec<PortProcess> = Vec::new();
    let mut seen_ports: HashMap<u16, bool> = HashMap::new();

    // TCP listening ports
    let output = crate::process_utils::command("netstat")
        .args(["-ano", "-p", "TCP"])
        .output()
        .map_err(|e| format!("Failed to run netstat: {}", e))?;

    let stdout = String::from_utf8_lossy(&output.stdout);

    for line in stdout.lines() {
        if line.contains("LISTENING") {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 5 {
                let local_addr = parts[1];
                if let Some(port_str) = local_addr.split(':').last() {
                    if let Ok(port) = port_str.parse::<u16>() {
                        if seen_ports.contains_key(&port) {
                            continue;
                        }
                        seen_ports.insert(port, true);

                        let pid: u32 = parts[4].parse().unwrap_or(0);
                        if pid == 0 {
                            continue;
                        }

                        let (process_name, command, user) = get_process_info_windows(pid);

                        processes.push(PortProcess {
                            port,
                            pid,
                            process_name,
                            command,
                            user,
                            protocol: "tcp".to_string(),
                            local_address: Some(local_addr.to_string()),
                            state: Some("LISTENING".to_string()),
                        });
                    }
                }
            }
        }
    }

    // Sort by port number
    processes.sort_by(|a, b| a.port.cmp(&b.port));

    Ok(processes)
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn get_process_on_port_unix(port: u16, _platform: &str) -> Result<Option<PortProcess>, String> {
    use std::process::Command;

    // Use lsof to find the process
    let output = crate::process_utils::command("lsof")
        .args(["-i", &format!(":{}", port), "-P", "-n"])
        .output()
        .map_err(|e| format!("Failed to run lsof: {}", e))?;

    let stdout = String::from_utf8_lossy(&output.stdout);

    // Skip header line
    for line in stdout.lines().skip(1) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 9 {
            let process_name = parts[0].to_string();
            let pid: u32 = parts[1].parse().unwrap_or(0);
            let user = parts[2].to_string();
            let protocol = parts[7].to_lowercase();
            let local_addr = parts[8].to_string();

            // Parse state from the connection info
            let state = if parts.len() > 9 {
                Some(
                    parts[9]
                        .trim_start_matches('(')
                        .trim_end_matches(')')
                        .to_string(),
                )
            } else {
                None
            };

            // Get full command line
            let cmd_output = crate::process_utils::command("ps")
                .args(["-p", &pid.to_string(), "-o", "command="])
                .output();

            let command = match cmd_output {
                Ok(out) => String::from_utf8_lossy(&out.stdout).trim().to_string(),
                Err(_) => process_name.clone(),
            };

            return Ok(Some(PortProcess {
                port,
                pid,
                process_name,
                command,
                user,
                protocol,
                local_address: Some(local_addr),
                state,
            }));
        }
    }

    Ok(None)
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn list_listening_ports_unix(_platform: &str) -> Result<Vec<PortProcess>, String> {
    use std::collections::HashMap;
    use std::process::Command;

    let mut processes: Vec<PortProcess> = Vec::new();
    let mut seen_ports: HashMap<u16, bool> = HashMap::new();

    // Use lsof to list all listening ports
    let output = crate::process_utils::command("lsof")
        .args(["-i", "-P", "-n", "-sTCP:LISTEN"])
        .output()
        .map_err(|e| format!("Failed to run lsof: {}", e))?;

    let stdout = String::from_utf8_lossy(&output.stdout);

    // Skip header line
    for line in stdout.lines().skip(1) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 9 {
            let process_name = parts[0].to_string();
            let pid: u32 = parts[1].parse().unwrap_or(0);
            let user = parts[2].to_string();
            let protocol = parts[7].to_lowercase();
            let local_addr = parts[8].to_string();

            // Extract port from address (e.g., "*:3000" or "127.0.0.1:8080")
            let port = if let Some(port_str) = local_addr.split(':').last() {
                port_str.parse::<u16>().unwrap_or(0)
            } else {
                continue;
            };

            if port == 0 || seen_ports.contains_key(&port) {
                continue;
            }
            seen_ports.insert(port, true);

            // Get full command line
            let cmd_output = crate::process_utils::command("ps")
                .args(["-p", &pid.to_string(), "-o", "command="])
                .output();

            let command = match cmd_output {
                Ok(out) => String::from_utf8_lossy(&out.stdout).trim().to_string(),
                Err(_) => process_name.clone(),
            };

            processes.push(PortProcess {
                port,
                pid,
                process_name,
                command,
                user,
                protocol,
                local_address: Some(local_addr),
                state: Some("LISTEN".to_string()),
            });
        }
    }

    // Sort by port number
    processes.sort_by(|a, b| a.port.cmp(&b.port));

    Ok(processes)
}

/// Kill a process and all its child processes (process tree)
/// This is important for terminals as the shell may spawn child processes
fn kill_process_tree(pid: u32) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use std::process::Command;

        // Use taskkill with /T to kill process tree
        let output = crate::process_utils::command("taskkill")
            .args(["/F", "/T", "/PID", &pid.to_string()])
            .output()
            .map_err(|e| format!("Failed to run taskkill: {}", e))?;

        if output.status.success() {
            Ok(())
        } else {
            // Taskkill may fail if process already exited, which is OK
            let stderr = String::from_utf8_lossy(&output.stderr);
            if stderr.contains("not found") || stderr.contains("ERROR: The process") {
                Ok(()) // Process already gone
            } else {
                Err(format!("Failed to kill process tree: {}", stderr))
            }
        }
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        use std::process::Command;

        // On Unix, send SIGTERM to the process group (negative PID)
        // This requires the shell to be a process group leader
        // First try SIGTERM to the process group
        let pgid = pid.to_string();

        // Try to kill the process group first (will kill all children)
        let _ = crate::process_utils::command("kill")
            .args(["-TERM", "-", &pgid])
            .output();

        // Also kill the process directly
        let _ = crate::process_utils::command("kill")
            .args(["-TERM", &pgid])
            .output();

        // Wait briefly for processes to terminate
        std::thread::sleep(std::time::Duration::from_millis(100));

        // Force kill if still running
        let _ = crate::process_utils::command("kill")
            .args(["-KILL", "-", &pgid])
            .output();
        let _ = crate::process_utils::command("kill")
            .args(["-KILL", &pgid])
            .output();

        Ok(())
    }
}

/// Kill a process by PID
fn kill_process_by_pid(pid: u32) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use std::process::Command;

        let output = crate::process_utils::command("taskkill")
            .args(["/F", "/PID", &pid.to_string()])
            .output()
            .map_err(|e| format!("Failed to run taskkill: {}", e))?;

        if output.status.success() {
            Ok(())
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            Err(format!("Failed to kill process: {}", stderr))
        }
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        use std::process::Command;

        // Try SIGTERM first
        let output = crate::process_utils::command("kill")
            .args(["-15", &pid.to_string()])
            .output()
            .map_err(|e| format!("Failed to run kill: {}", e))?;

        if output.status.success() {
            // Wait a moment and check if process is still running
            std::thread::sleep(std::time::Duration::from_millis(500));

            // Check if process still exists
            let check = crate::process_utils::command("kill")
                .args(["-0", &pid.to_string()])
                .output();

            if let Ok(out) = check {
                if out.status.success() {
                    // Process still running, use SIGKILL
                    let _ = crate::process_utils::command("kill")
                        .args(["-9", &pid.to_string()])
                        .output();
                }
            }

            Ok(())
        } else {
            // Try SIGKILL as fallback
            let output = crate::process_utils::command("kill")
                .args(["-9", &pid.to_string()])
                .output()
                .map_err(|e| format!("Failed to run kill -9: {}", e))?;

            if output.status.success() {
                Ok(())
            } else {
                let stderr = String::from_utf8_lossy(&output.stderr);
                Err(format!("Failed to kill process: {}", stderr))
            }
        }
    }
}
