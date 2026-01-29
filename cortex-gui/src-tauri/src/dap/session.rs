//! Debug Session management
//!
//! Handles the lifecycle of a debug session including starting adapters,
//! managing breakpoints, and coordinating debug state.

use std::collections::HashMap;
use std::sync::Arc;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use tokio::sync::{RwLock, mpsc};

use super::client::DapClient;
use super::protocol::*;
use super::transport::Transport;

/// Configuration for starting a debug session
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DebugSessionConfig {
    /// Unique session ID
    pub id: String,
    /// Name of this debug configuration
    pub name: String,
    /// Type of debug adapter (node, python, etc.)
    #[serde(rename = "type")]
    pub type_: String,
    /// Request type (launch or attach)
    pub request: String,
    /// Program to debug (for launch)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub program: Option<String>,
    /// Arguments to pass to the program
    #[serde(skip_serializing_if = "Option::is_none")]
    pub args: Option<Vec<String>>,
    /// Working directory
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    /// Environment variables
    #[serde(skip_serializing_if = "Option::is_none")]
    pub env: Option<HashMap<String, String>>,
    /// Stop on entry point
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stop_on_entry: Option<bool>,
    /// Console type (internalConsole, integratedTerminal, externalTerminal)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub console: Option<String>,
    /// Port for attach (for attach requests)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    /// Host for attach
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    /// Path to debug adapter executable (if custom)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub adapter_path: Option<String>,
    /// Additional adapter-specific arguments
    #[serde(skip_serializing_if = "Option::is_none")]
    pub adapter_args: Option<Vec<String>>,
    /// Additional configuration passed directly to the adapter
    #[serde(flatten)]
    pub additional: HashMap<String, serde_json::Value>,
}

impl DebugSessionConfig {
    /// Get the launch/attach configuration to send to the adapter
    pub fn to_adapter_config(&self) -> serde_json::Value {
        let mut config = serde_json::json!({
            "type": self.type_,
            "request": self.request,
            "name": self.name,
        });

        if let Some(program) = &self.program {
            config["program"] = serde_json::Value::String(program.clone());
        }
        if let Some(args) = &self.args {
            config["args"] = serde_json::to_value(args).unwrap_or_default();
        }
        if let Some(cwd) = &self.cwd {
            config["cwd"] = serde_json::Value::String(cwd.clone());
        }
        if let Some(env) = &self.env {
            config["env"] = serde_json::to_value(env).unwrap_or_default();
        }
        if let Some(stop_on_entry) = self.stop_on_entry {
            config["stopOnEntry"] = serde_json::Value::Bool(stop_on_entry);
        }
        if let Some(console) = &self.console {
            config["console"] = serde_json::Value::String(console.clone());
        }
        if let Some(port) = self.port {
            config["port"] = serde_json::Value::Number(port.into());
        }
        if let Some(host) = &self.host {
            config["host"] = serde_json::Value::String(host.clone());
        }

        // Merge additional config
        if let serde_json::Value::Object(map) = &mut config {
            for (key, value) in &self.additional {
                map.insert(key.clone(), value.clone());
            }
        }

        config
    }
}

/// Current state of a debug session
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum DebugSessionState {
    /// Session is initializing
    Initializing,
    /// Session is running (not stopped)
    Running,
    /// Session is stopped (hit breakpoint, exception, etc.)
    Stopped {
        reason: String,
        thread_id: Option<i64>,
        description: Option<String>,
    },
    /// Session has ended
    Ended,
}

/// A breakpoint in the debug session
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionBreakpoint {
    /// Unique ID assigned by the adapter
    pub id: Option<i64>,
    /// File path
    pub path: String,
    /// Line number (1-based)
    pub line: i64,
    /// Column number (optional, 1-based)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub column: Option<i64>,
    /// Whether the breakpoint is verified by the adapter
    pub verified: bool,
    /// Optional condition expression
    #[serde(skip_serializing_if = "Option::is_none")]
    pub condition: Option<String>,
    /// Optional hit condition
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hit_condition: Option<String>,
    /// Optional log message
    #[serde(skip_serializing_if = "Option::is_none")]
    pub log_message: Option<String>,
    /// Adapter message (e.g., why breakpoint couldn't be verified)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

/// A debug session
pub struct DebugSession {
    /// Session configuration
    pub config: DebugSessionConfig,
    /// DAP client
    client: Arc<DapClient>,
    /// Current state
    state: Arc<RwLock<DebugSessionState>>,
    /// Breakpoints by file path
    breakpoints: Arc<RwLock<HashMap<String, Vec<SessionBreakpoint>>>>,
    /// Function breakpoints
    function_breakpoints: Arc<RwLock<Vec<SessionBreakpoint>>>,
    /// Current threads
    threads: Arc<RwLock<Vec<Thread>>>,
    /// Current stack frames (per thread)
    stack_frames: Arc<RwLock<HashMap<i64, Vec<StackFrame>>>>,
    /// Current active thread ID
    active_thread_id: Arc<RwLock<Option<i64>>>,
    /// Current active frame ID
    active_frame_id: Arc<RwLock<Option<i64>>>,
    /// Event receiver
    event_rx: mpsc::UnboundedReceiver<DapEvent>,
    /// Event sender for external consumers
    external_event_tx: mpsc::UnboundedSender<DebugSessionEvent>,
    /// Adapter capabilities
    capabilities: Arc<RwLock<Option<Capabilities>>>,
}

/// Events emitted by a debug session for UI updates
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum DebugSessionEvent {
    /// Session state changed
    StateChanged { state: DebugSessionState },
    /// Breakpoints changed
    BreakpointsChanged {
        path: String,
        breakpoints: Vec<SessionBreakpoint>,
    },
    /// Threads updated
    ThreadsUpdated { threads: Vec<Thread> },
    /// Stack trace updated
    StackTraceUpdated {
        thread_id: i64,
        frames: Vec<StackFrame>,
    },
    /// Variables updated
    VariablesUpdated { variables: Vec<Variable> },
    /// Output received
    Output {
        category: String,
        output: String,
        source: Option<String>,
        line: Option<i64>,
    },
    /// Session terminated
    Terminated { restart: bool },
    /// Session exited
    Exited { exit_code: i64 },
}

impl DebugSession {
    /// Create a new debug session
    pub async fn new(
        config: DebugSessionConfig,
        external_event_tx: mpsc::UnboundedSender<DebugSessionEvent>,
    ) -> Result<Self> {
        let (event_tx, event_rx) = mpsc::unbounded_channel();

        // Determine adapter command based on type
        let (command, args) = Self::get_adapter_command(&config)?;

        // Create transport
        let transport =
            Transport::spawn_stdio(&command, &args, config.cwd.as_deref(), config.env.as_ref())
                .await?;

        let client = Arc::new(DapClient::new(transport, event_tx));

        Ok(Self {
            config,
            client,
            state: Arc::new(RwLock::new(DebugSessionState::Initializing)),
            breakpoints: Arc::new(RwLock::new(HashMap::new())),
            function_breakpoints: Arc::new(RwLock::new(vec![])),
            threads: Arc::new(RwLock::new(vec![])),
            stack_frames: Arc::new(RwLock::new(HashMap::new())),
            active_thread_id: Arc::new(RwLock::new(None)),
            active_frame_id: Arc::new(RwLock::new(None)),
            event_rx,
            external_event_tx,
            capabilities: Arc::new(RwLock::new(None)),
        })
    }

    /// Get the debug adapter command for a given type
    fn get_adapter_command(config: &DebugSessionConfig) -> Result<(String, Vec<String>)> {
        // If custom adapter path is provided, use it
        if let Some(adapter_path) = &config.adapter_path {
            let args = config.adapter_args.clone().unwrap_or_default();
            return Ok((adapter_path.clone(), args));
        }

        // Determine command based on adapter type
        match config.type_.to_lowercase().as_str() {
            "node" | "pwa-node" | "node2" => {
                // Try to find js-debug or node-debug adapter
                // First check common VS Code extension locations
                let possible_adapters = [
                    // VS Code's js-debug extension (most common)
                    dirs::home_dir()
                        .map(|h| h.join(".vscode/extensions"))
                        .and_then(|ext_dir| {
                            std::fs::read_dir(&ext_dir).ok().and_then(|entries| {
                                entries
                                    .filter_map(|e| e.ok())
                                    .find(|e| {
                                        e.file_name()
                                            .to_string_lossy()
                                            .starts_with("ms-vscode.js-debug-")
                                    })
                                    .map(|e| e.path().join("src/dapDebugServer.js"))
                            })
                        }),
                    // VS Code Insiders
                    dirs::home_dir()
                        .map(|h| h.join(".vscode-insiders/extensions"))
                        .and_then(|ext_dir| {
                            std::fs::read_dir(&ext_dir).ok().and_then(|entries| {
                                entries
                                    .filter_map(|e| e.ok())
                                    .find(|e| {
                                        e.file_name()
                                            .to_string_lossy()
                                            .starts_with("ms-vscode.js-debug-")
                                    })
                                    .map(|e| e.path().join("src/dapDebugServer.js"))
                            })
                        }),
                ];

                for adapter_path in possible_adapters.into_iter().flatten() {
                    if adapter_path.exists() {
                        return Ok((
                            "node".to_string(),
                            vec![adapter_path.to_string_lossy().to_string()],
                        ));
                    }
                }

                // Fallback to using node --inspect with a wrapper approach
                // This provides basic debugging but isn't full DAP
                anyhow::bail!(
                    "Could not find Node.js debug adapter. Please install VS Code's 'JavaScript Debugger' extension, \
                     or provide a custom adapter path in the configuration."
                )
            }
            "python" | "debugpy" => {
                // Use debugpy as a DAP server
                // debugpy supports running as a DAP server via: python -m debugpy.adapter
                Ok((
                    "python".to_string(),
                    vec!["-m".to_string(), "debugpy.adapter".to_string()],
                ))
            }
            "go" | "delve" => {
                // Use delve in DAP mode
                Ok(("dlv".to_string(), vec!["dap".to_string()]))
            }
            "lldb" | "codelldb" => {
                // Try to find codelldb or lldb-vscode
                let possible_adapters = [
                    // codelldb from VS Code
                    dirs::home_dir()
                        .map(|h| h.join(".vscode/extensions"))
                        .and_then(|ext_dir| {
                            std::fs::read_dir(&ext_dir).ok().and_then(|entries| {
                                entries
                                    .filter_map(|e| e.ok())
                                    .find(|e| {
                                        e.file_name()
                                            .to_string_lossy()
                                            .starts_with("vadimcn.vscode-lldb-")
                                    })
                                    .map(|e| e.path().join("adapter/codelldb"))
                            })
                        }),
                ];

                for adapter_path in possible_adapters.into_iter().flatten() {
                    if adapter_path.exists() {
                        return Ok((adapter_path.to_string_lossy().to_string(), vec![]));
                    }
                }

                // Try system-installed lldb-vscode
                Ok(("lldb-vscode".to_string(), vec![]))
            }
            "cppdbg" | "cppvsdbg" => {
                // For C++ debugging via cpptools
                let possible_adapters = [dirs::home_dir()
                    .map(|h| h.join(".vscode/extensions"))
                    .and_then(|ext_dir| {
                        std::fs::read_dir(&ext_dir).ok().and_then(|entries| {
                            entries
                                .filter_map(|e| e.ok())
                                .find(|e| {
                                    e.file_name()
                                        .to_string_lossy()
                                        .starts_with("ms-vscode.cpptools-")
                                })
                                .map(|e| {
                                    #[cfg(target_os = "windows")]
                                    {
                                        e.path().join("debugAdapters/vsdbg/bin/vsdbg.exe")
                                    }
                                    #[cfg(not(target_os = "windows"))]
                                    {
                                        e.path().join("debugAdapters/bin/OpenDebugAD7")
                                    }
                                })
                        })
                    })];

                for adapter_path in possible_adapters.into_iter().flatten() {
                    if adapter_path.exists() {
                        return Ok((adapter_path.to_string_lossy().to_string(), vec![]));
                    }
                }

                anyhow::bail!(
                    "Could not find C++ debug adapter. Please install VS Code's 'C/C++' extension, \
                     or provide a custom adapter path."
                )
            }
            "rust" => {
                // For Rust, prefer codelldb, fallback to lldb
                Self::get_adapter_command(&DebugSessionConfig {
                    type_: "lldb".to_string(),
                    ..config.clone()
                })
            }
            other => {
                anyhow::bail!(
                    "Unknown debug adapter type: '{}'. Supported types: node, python, go, lldb, cppdbg, rust. \
                     For other adapters, please provide 'adapterPath' in the configuration.",
                    other
                )
            }
        }
    }

    /// Start the debug session
    pub async fn start(&mut self) -> Result<()> {
        // Start the message receive loop
        let client = self.client.clone();
        client.start_receive_loop();

        // Initialize the adapter
        let capabilities = self.client.initialize(&self.config.type_).await?;
        *self.capabilities.write().await = Some(capabilities.clone());

        // Send launch or attach request
        let adapter_config = self.config.to_adapter_config();
        if self.config.request == "attach" {
            self.client.attach(adapter_config).await?;
        } else {
            self.client.launch(adapter_config).await?;
        }

        // Send configuration done if supported
        if capabilities
            .supports_configuration_done_request
            .unwrap_or(false)
        {
            self.client.configuration_done().await?;
        }

        // Update state
        *self.state.write().await = DebugSessionState::Running;
        self.external_event_tx
            .send(DebugSessionEvent::StateChanged {
                state: DebugSessionState::Running,
            })
            .ok();

        Ok(())
    }

    /// Process events from the adapter
    pub async fn process_events(&mut self) {
        while let Some(event) = self.event_rx.recv().await {
            if let Err(e) = self.handle_event(event).await {
                tracing::error!("Error handling event: {}", e);
            }
        }
    }

    /// Handle a DAP event
    async fn handle_event(&self, event: DapEvent) -> Result<()> {
        match event.event.as_str() {
            "stopped" => {
                if let Some(body) = event.body {
                    let stopped: StoppedEventBody = serde_json::from_value(body)?;
                    let state = DebugSessionState::Stopped {
                        reason: stopped.reason.clone(),
                        thread_id: stopped.thread_id,
                        description: stopped.description.clone(),
                    };
                    *self.state.write().await = state.clone();

                    // Set active thread
                    if let Some(thread_id) = stopped.thread_id {
                        *self.active_thread_id.write().await = Some(thread_id);
                    }

                    self.external_event_tx
                        .send(DebugSessionEvent::StateChanged { state })
                        .ok();

                    // Fetch threads and stack trace
                    self.refresh_threads().await.ok();
                    if let Some(thread_id) = stopped.thread_id {
                        self.refresh_stack_trace(thread_id).await.ok();
                    }
                }
            }
            "continued" => {
                *self.state.write().await = DebugSessionState::Running;
                self.external_event_tx
                    .send(DebugSessionEvent::StateChanged {
                        state: DebugSessionState::Running,
                    })
                    .ok();
            }
            "terminated" => {
                let restart = event
                    .body
                    .and_then(|b| serde_json::from_value::<TerminatedEventBody>(b).ok())
                    .and_then(|t| t.restart)
                    .is_some();

                *self.state.write().await = DebugSessionState::Ended;
                self.external_event_tx
                    .send(DebugSessionEvent::Terminated { restart })
                    .ok();
            }
            "exited" => {
                if let Some(body) = event.body {
                    let exited: ExitedEventBody = serde_json::from_value(body)?;
                    *self.state.write().await = DebugSessionState::Ended;
                    self.external_event_tx
                        .send(DebugSessionEvent::Exited {
                            exit_code: exited.exit_code,
                        })
                        .ok();
                }
            }
            "output" => {
                if let Some(body) = event.body {
                    let output: OutputEventBody = serde_json::from_value(body)?;
                    self.external_event_tx
                        .send(DebugSessionEvent::Output {
                            category: output.category.unwrap_or_else(|| "console".to_string()),
                            output: output.output,
                            source: output.source.and_then(|s| s.path),
                            line: output.line,
                        })
                        .ok();
                }
            }
            "thread" => {
                // Thread started/exited, refresh thread list
                self.refresh_threads().await.ok();
            }
            "breakpoint" => {
                if let Some(body) = event.body {
                    let bp_event: BreakpointEventBody = serde_json::from_value(body)?;
                    // Update breakpoint in our local state
                    if let Some(path) = bp_event
                        .breakpoint
                        .source
                        .as_ref()
                        .and_then(|s| s.path.as_ref())
                    {
                        let mut breakpoints = self.breakpoints.write().await;
                        if let Some(file_bps) = breakpoints.get_mut(path) {
                            for bp in file_bps.iter_mut() {
                                if bp.id == bp_event.breakpoint.id {
                                    bp.verified = bp_event.breakpoint.verified;
                                    bp.line = bp_event.breakpoint.line.unwrap_or(bp.line);
                                    bp.message = bp_event.breakpoint.message.clone();
                                }
                            }
                            self.external_event_tx
                                .send(DebugSessionEvent::BreakpointsChanged {
                                    path: path.clone(),
                                    breakpoints: file_bps.clone(),
                                })
                                .ok();
                        }
                    } else if let Some(bp_id) = bp_event.breakpoint.id {
                        // Might be a function breakpoint
                        let mut function_bps = self.function_breakpoints.write().await;
                        let mut found = false;
                        for bp in function_bps.iter_mut() {
                            if bp.id == Some(bp_id) {
                                bp.verified = bp_event.breakpoint.verified;
                                bp.message = bp_event.breakpoint.message.clone();
                                found = true;
                            }
                        }
                        if found {
                            self.external_event_tx
                                .send(DebugSessionEvent::BreakpointsChanged {
                                    path: "[functions]".to_string(),
                                    breakpoints: function_bps.clone(),
                                })
                                .ok();
                        }
                    }
                }
            }
            _ => {
                tracing::debug!("Unhandled event: {}", event.event);
            }
        }
        Ok(())
    }

    /// Refresh threads list
    async fn refresh_threads(&self) -> Result<()> {
        let threads = self.client.threads().await?;
        *self.threads.write().await = threads.clone();
        self.external_event_tx
            .send(DebugSessionEvent::ThreadsUpdated { threads })
            .ok();
        Ok(())
    }

    /// Refresh stack trace for a thread
    async fn refresh_stack_trace(&self, thread_id: i64) -> Result<()> {
        let frames = self.client.stack_trace(thread_id).await?;
        self.stack_frames
            .write()
            .await
            .insert(thread_id, frames.clone());

        // Set active frame to top frame
        if let Some(frame) = frames.first() {
            *self.active_frame_id.write().await = Some(frame.id);
        }

        self.external_event_tx
            .send(DebugSessionEvent::StackTraceUpdated { thread_id, frames })
            .ok();
        Ok(())
    }

    // ============== Public API ==============

    /// Set breakpoints for a file
    pub async fn set_breakpoints(
        &self,
        path: &str,
        lines: Vec<i64>,
        conditions: Option<Vec<Option<String>>>,
    ) -> Result<Vec<SessionBreakpoint>> {
        let source_breakpoints: Vec<SourceBreakpoint> = lines
            .iter()
            .enumerate()
            .map(|(i, &line)| SourceBreakpoint {
                line,
                column: None,
                condition: conditions
                    .as_ref()
                    .and_then(|c| c.get(i).cloned().flatten()),
                hit_condition: None,
                log_message: None,
            })
            .collect();

        let adapter_breakpoints = self
            .client
            .set_breakpoints(path, source_breakpoints)
            .await?;

        let session_breakpoints: Vec<SessionBreakpoint> = adapter_breakpoints
            .into_iter()
            .zip(lines.iter())
            .map(|(bp, &requested_line)| SessionBreakpoint {
                id: bp.id,
                path: path.to_string(),
                line: bp.line.unwrap_or(requested_line),
                column: bp.column,
                verified: bp.verified,
                condition: None,
                hit_condition: None,
                log_message: None,
                message: bp.message,
            })
            .collect();

        // Update local breakpoints
        self.breakpoints
            .write()
            .await
            .insert(path.to_string(), session_breakpoints.clone());

        self.external_event_tx
            .send(DebugSessionEvent::BreakpointsChanged {
                path: path.to_string(),
                breakpoints: session_breakpoints.clone(),
            })
            .ok();

        Ok(session_breakpoints)
    }

    /// Toggle a breakpoint at a specific line
    pub async fn toggle_breakpoint(&self, path: &str, line: i64) -> Result<Vec<SessionBreakpoint>> {
        let mut breakpoints = self.breakpoints.write().await;
        let file_bps = breakpoints.entry(path.to_string()).or_insert_with(Vec::new);

        // Check if breakpoint exists at this line
        let existing_idx = file_bps.iter().position(|bp| bp.line == line);

        let lines: Vec<i64> = if let Some(idx) = existing_idx {
            // Remove existing breakpoint
            file_bps.remove(idx);
            file_bps.iter().map(|bp| bp.line).collect()
        } else {
            // Add new breakpoint
            let mut lines: Vec<i64> = file_bps.iter().map(|bp| bp.line).collect();
            lines.push(line);
            lines.sort();
            lines
        };

        drop(breakpoints);

        // Set breakpoints on adapter
        self.set_breakpoints(path, lines, None).await
    }

    /// Set function breakpoints
    pub async fn set_function_breakpoints(
        &self,
        function_names: Vec<String>,
        conditions: Option<Vec<Option<String>>>,
    ) -> Result<Vec<SessionBreakpoint>> {
        let function_breakpoints: Vec<FunctionBreakpoint> = function_names
            .iter()
            .enumerate()
            .map(|(i, name)| FunctionBreakpoint {
                name: name.clone(),
                condition: conditions
                    .as_ref()
                    .and_then(|c| c.get(i).cloned().flatten()),
                hit_condition: None,
            })
            .collect();

        let adapter_breakpoints = self
            .client
            .set_function_breakpoints(function_breakpoints)
            .await?;

        let session_breakpoints: Vec<SessionBreakpoint> = adapter_breakpoints
            .into_iter()
            .zip(function_names.iter())
            .map(|(bp, name)| SessionBreakpoint {
                id: bp.id,
                path: name.clone(), // Use function name as path for lack of better field
                line: bp.line.unwrap_or(0),
                column: bp.column,
                verified: bp.verified,
                condition: None,
                hit_condition: None,
                log_message: None,
                message: bp.message,
            })
            .collect();

        // Update local function breakpoints
        *self.function_breakpoints.write().await = session_breakpoints.clone();

        // Notify frontend (we might need a new event type or reuse BreakpointsChanged)
        // For now let's use an empty path to signify function breakpoints
        self.external_event_tx
            .send(DebugSessionEvent::BreakpointsChanged {
                path: "[functions]".to_string(),
                breakpoints: session_breakpoints.clone(),
            })
            .ok();

        Ok(session_breakpoints)
    }

    /// Continue execution
    pub async fn continue_(&self) -> Result<()> {
        if let Some(thread_id) = *self.active_thread_id.read().await {
            self.client.continue_(thread_id).await?;
        }
        Ok(())
    }

    /// Pause execution
    pub async fn pause(&self) -> Result<()> {
        if let Some(thread_id) = *self.active_thread_id.read().await {
            self.client.pause(thread_id).await?;
        } else {
            // Pause first thread
            let threads = self.threads.read().await;
            if let Some(thread) = threads.first() {
                self.client.pause(thread.id).await?;
            }
        }
        Ok(())
    }

    /// Step over (next line)
    pub async fn step_over(&self) -> Result<()> {
        if let Some(thread_id) = *self.active_thread_id.read().await {
            self.client.next(thread_id).await?;
        }
        Ok(())
    }

    /// Step into function
    pub async fn step_into(&self) -> Result<()> {
        if let Some(thread_id) = *self.active_thread_id.read().await {
            self.client.step_in(thread_id).await?;
        }
        Ok(())
    }

    /// Step out of function
    pub async fn step_out(&self) -> Result<()> {
        if let Some(thread_id) = *self.active_thread_id.read().await {
            self.client.step_out(thread_id).await?;
        }
        Ok(())
    }

    /// Step back (reverse debugging)
    pub async fn step_back(&self) -> Result<()> {
        if let Some(thread_id) = *self.active_thread_id.read().await {
            self.client.step_back(thread_id).await?;
        }
        Ok(())
    }

    /// Reverse continue (reverse debugging)
    pub async fn reverse_continue(&self) -> Result<()> {
        if let Some(thread_id) = *self.active_thread_id.read().await {
            self.client.reverse_continue(thread_id).await?;
        }
        Ok(())
    }

    /// Get scopes for a stack frame
    pub async fn get_scopes(&self, frame_id: i64) -> Result<Vec<Scope>> {
        self.client.scopes(frame_id).await
    }

    /// Get variables for current frame
    pub async fn get_variables(&self) -> Result<Vec<Variable>> {
        let frame_id = self.active_frame_id.read().await;
        let frame_id = frame_id.context("No active frame")?;

        let scopes = self.client.scopes(frame_id).await?;
        let mut all_variables = Vec::new();

        for scope in scopes {
            let variables = self.client.variables(scope.variables_reference).await?;
            all_variables.extend(variables);
        }

        self.external_event_tx
            .send(DebugSessionEvent::VariablesUpdated {
                variables: all_variables.clone(),
            })
            .ok();

        Ok(all_variables)
    }

    /// Expand a variable (get children)
    pub async fn expand_variable(&self, variables_reference: i64) -> Result<Vec<Variable>> {
        self.client.variables(variables_reference).await
    }

    /// Expand a variable with paging support (get children with start/count)
    pub async fn expand_variable_paged(
        &self,
        variables_reference: i64,
        start: Option<i64>,
        count: Option<i64>,
    ) -> Result<Vec<Variable>> {
        self.client
            .variables_paged(variables_reference, start, count)
            .await
    }

    /// Evaluate an expression
    pub async fn evaluate(
        &self,
        expression: &str,
        context: Option<&str>,
    ) -> Result<EvaluateResponse> {
        let frame_id = *self.active_frame_id.read().await;
        self.client.evaluate(expression, frame_id, context).await
    }

    /// Set the value of a variable
    pub async fn set_variable(
        &self,
        variables_reference: i64,
        name: &str,
        value: &str,
    ) -> Result<SetVariableResponse> {
        self.client
            .set_variable(variables_reference, name, value)
            .await
    }

    /// Get completions for debug console input
    pub async fn completions(
        &self,
        text: &str,
        column: i64,
        line: Option<i64>,
    ) -> Result<CompletionsResponse> {
        let frame_id = *self.active_frame_id.read().await;
        self.client.completions(frame_id, text, column, line).await
    }

    /// Step to next instruction (instruction-level stepping)
    pub async fn step_instruction(&self) -> Result<()> {
        if let Some(thread_id) = *self.active_thread_id.read().await {
            self.client.step_instruction(thread_id).await?;
        }
        Ok(())
    }

    /// Disassemble code at a memory reference
    pub async fn disassemble(
        &self,
        memory_reference: &str,
        offset: Option<i64>,
        instruction_offset: Option<i64>,
        instruction_count: i64,
        resolve_symbols: Option<bool>,
    ) -> Result<DisassembleResponse> {
        self.client
            .disassemble(
                memory_reference,
                offset,
                instruction_offset,
                instruction_count,
                resolve_symbols,
            )
            .await
    }

    /// Read memory from the debuggee
    pub async fn read_memory(
        &self,
        memory_reference: &str,
        offset: Option<i64>,
        count: i64,
    ) -> Result<ReadMemoryResponse> {
        self.client
            .read_memory(memory_reference, offset, count)
            .await
    }

    /// Write memory to the debuggee
    pub async fn write_memory(
        &self,
        memory_reference: &str,
        offset: Option<i64>,
        data: &str,
        allow_partial: Option<bool>,
    ) -> Result<WriteMemoryResponse> {
        self.client
            .write_memory(memory_reference, offset, data, allow_partial)
            .await
    }

    /// Set instruction breakpoints
    pub async fn set_instruction_breakpoints(
        &self,
        breakpoints: Vec<InstructionBreakpoint>,
    ) -> Result<Vec<Breakpoint>> {
        self.client.set_instruction_breakpoints(breakpoints).await
    }

    /// Set data breakpoints (watchpoints)
    pub async fn set_data_breakpoints(
        &self,
        breakpoints: Vec<DataBreakpoint>,
    ) -> Result<Vec<Breakpoint>> {
        self.client.set_data_breakpoints(breakpoints).await
    }

    /// Set exception breakpoints
    pub async fn set_exception_breakpoints(
        &self,
        filters: Vec<String>,
        filter_options: Option<Vec<ExceptionFilterOptions>>,
        exception_options: Option<Vec<ExceptionOptions>>,
    ) -> Result<Option<Vec<Breakpoint>>> {
        self.client
            .set_exception_breakpoints(filters, filter_options, exception_options)
            .await
    }

    /// Stop the debug session
    pub async fn stop(&self, terminate_debuggee: bool) -> Result<()> {
        self.client.disconnect(false, terminate_debuggee).await?;
        *self.state.write().await = DebugSessionState::Ended;
        self.external_event_tx
            .send(DebugSessionEvent::StateChanged {
                state: DebugSessionState::Ended,
            })
            .ok();
        Ok(())
    }

    /// Restart the debug session
    pub async fn restart(&mut self) -> Result<()> {
        // Stop current session
        self.client.terminate(true).await.ok();

        // Wait a bit
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;

        // Start again
        self.start().await
    }

    /// Get current state
    pub async fn state(&self) -> DebugSessionState {
        self.state.read().await.clone()
    }

    /// Get current threads
    pub async fn threads(&self) -> Vec<Thread> {
        self.threads.read().await.clone()
    }

    /// Get stack frames for a thread
    pub async fn stack_frames(&self, thread_id: i64) -> Vec<StackFrame> {
        self.stack_frames
            .read()
            .await
            .get(&thread_id)
            .cloned()
            .unwrap_or_default()
    }

    /// Get all breakpoints
    pub async fn breakpoints(&self) -> HashMap<String, Vec<SessionBreakpoint>> {
        self.breakpoints.read().await.clone()
    }

    /// Set active thread
    pub async fn set_active_thread(&self, thread_id: i64) {
        *self.active_thread_id.write().await = Some(thread_id);
        self.refresh_stack_trace(thread_id).await.ok();
    }

    /// Set active frame
    pub async fn set_active_frame(&self, frame_id: i64) {
        *self.active_frame_id.write().await = Some(frame_id);
    }

    /// Get active thread ID
    pub async fn active_thread_id(&self) -> Option<i64> {
        *self.active_thread_id.read().await
    }

    /// Get active frame ID
    pub async fn active_frame_id(&self) -> Option<i64> {
        *self.active_frame_id.read().await
    }

    /// Get adapter capabilities
    pub async fn capabilities(&self) -> Option<Capabilities> {
        self.capabilities.read().await.clone()
    }

    // ========================================================================
    // Additional VS Code DAP Features for 100% Parity
    // ========================================================================

    /// Restart execution from a specific stack frame
    pub async fn restart_frame(&self, frame_id: i64) -> Result<()> {
        self.client.restart_frame(frame_id).await
    }

    /// Get possible goto targets for a source location
    pub async fn goto_targets(
        &self,
        source_path: &str,
        line: i64,
        column: Option<i64>,
    ) -> Result<Vec<GotoTarget>> {
        self.client.goto_targets(source_path, line, column).await
    }

    /// Jump to a specific goto target
    pub async fn goto(&self, thread_id: i64, target_id: i64) -> Result<()> {
        self.client.goto(thread_id, target_id).await
    }

    /// Get possible step-in targets for the current position
    pub async fn step_in_targets(&self, frame_id: i64) -> Result<Vec<StepInTarget>> {
        self.client.step_in_targets(frame_id).await
    }

    /// Step into a specific target
    pub async fn step_in_target(&self, thread_id: i64, target_id: i64) -> Result<()> {
        self.client.step_in_target(thread_id, target_id).await
    }

    /// Terminate specific threads
    pub async fn terminate_threads(&self, thread_ids: Vec<i64>) -> Result<()> {
        self.client.terminate_threads(thread_ids).await
    }

    /// Set an expression value
    pub async fn set_expression(
        &self,
        expression: &str,
        value: &str,
        frame_id: Option<i64>,
    ) -> Result<SetExpressionResponse> {
        self.client
            .set_expression(expression, value, frame_id)
            .await
    }

    /// Cancel a pending request
    pub async fn cancel_request(
        &self,
        request_id: Option<i64>,
        progress_id: Option<String>,
    ) -> Result<()> {
        self.client.cancel_request(request_id, progress_id).await
    }

    /// Get loaded sources
    pub async fn loaded_sources(&self) -> Result<Vec<Source>> {
        self.client.loaded_sources().await
    }

    /// Get source content for a source reference
    pub async fn source(
        &self,
        source_reference: i64,
        source_path: Option<&str>,
    ) -> Result<SourceResponse> {
        self.client.source(source_reference, source_path).await
    }

    /// Get exception info for the current exception
    pub async fn exception_info(&self, thread_id: i64) -> Result<ExceptionInfoResponse> {
        self.client.exception_info(thread_id).await
    }

    /// Get data breakpoint info for a variable
    pub async fn data_breakpoint_info(
        &self,
        variables_reference: Option<i64>,
        name: &str,
        frame_id: Option<i64>,
    ) -> Result<DataBreakpointInfoResponse> {
        self.client
            .data_breakpoint_info(variables_reference, name, frame_id)
            .await
    }

    /// Get modules loaded by the debuggee
    pub async fn modules(&self, start: Option<i64>, count: Option<i64>) -> Result<ModulesResponse> {
        self.client.modules(start, count).await
    }
}
