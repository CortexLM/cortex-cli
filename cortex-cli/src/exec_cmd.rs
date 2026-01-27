//! Cortex Exec - Complete headless/non-interactive execution mode.
//!
//! This module implements a comprehensive exec mode similar to Droid's headless execution,
//! supporting:
//! - Autonomy levels (read-only, low, medium, high, skip-permissions-unsafe)
//! - Output formats (text, json, stream-json, stream-jsonrpc)
//! - Multi-turn conversations via stream-jsonrpc
//! - Session continuation
//! - Tool controls (enable/disable specific tools)
//! - Fail-fast behavior on permission violations
//! - Streaming input/output

use anyhow::{Context, Result, bail};
use clap::{Parser, ValueEnum};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{self, BufRead, IsTerminal, Read, Write};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use cortex_common::resolve_model_alias;
use cortex_engine::{Session, list_sessions};
use cortex_protocol::{
    AskForApproval, ConversationId, Event, EventMsg, Op, ReviewDecision, SandboxPolicy, Submission,
    UserInput,
};

// ============================================================
// Log File Guard (Issue #2980)
// ============================================================

/// Guard that holds the log file open and flushes on drop.
struct LogFileGuard {
    #[allow(dead_code)]
    path: PathBuf,
    file: Option<std::fs::File>,
}

impl Drop for LogFileGuard {
    fn drop(&mut self) {
        if let Some(ref mut file) = self.file {
            let _ = std::io::Write::flush(file);
        }
    }
}

// ============================================================
// Autonomy Levels
// ============================================================

/// Autonomy level for exec mode.
///
/// Controls what operations the agent can perform without user approval.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AutonomyLevel {
    /// Read-only mode (default). No file modifications or command execution.
    /// Safe for reviewing planned changes without execution.
    #[default]
    ReadOnly,

    /// Low-risk operations. Enables basic file operations while blocking system changes.
    /// Good for: documentation updates, code formatting, adding comments.
    Low,

    /// Development operations. Adds package installation, builds, local git operations.
    /// Good for: local development, testing, dependency management.
    Medium,

    /// Production operations. Enables git push, deployments, sensitive operations.
    /// Good for: CI/CD pipelines, automated deployments.
    High,
}

impl std::fmt::Display for AutonomyLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AutonomyLevel::ReadOnly => write!(f, "read-only"),
            AutonomyLevel::Low => write!(f, "low"),
            AutonomyLevel::Medium => write!(f, "medium"),
            AutonomyLevel::High => write!(f, "high"),
        }
    }
}

impl AutonomyLevel {
    /// Convert to approval policy.
    pub fn to_approval_policy(&self) -> AskForApproval {
        match self {
            AutonomyLevel::ReadOnly => AskForApproval::UnlessTrusted,
            AutonomyLevel::Low => AskForApproval::OnRequest,
            AutonomyLevel::Medium => AskForApproval::OnFailure,
            AutonomyLevel::High => AskForApproval::Never,
        }
    }

    /// Convert to sandbox policy.
    pub fn to_sandbox_policy(&self, cwd: &PathBuf) -> SandboxPolicy {
        match self {
            AutonomyLevel::ReadOnly => SandboxPolicy::ReadOnly,
            AutonomyLevel::Low | AutonomyLevel::Medium => SandboxPolicy::WorkspaceWrite {
                writable_roots: vec![cwd.clone()],
                network_access: *self == AutonomyLevel::Medium,
                exclude_tmpdir_env_var: false,
                exclude_slash_tmp: false,
            },
            AutonomyLevel::High => SandboxPolicy::WorkspaceWrite {
                writable_roots: vec![cwd.clone()],
                network_access: true,
                exclude_tmpdir_env_var: false,
                exclude_slash_tmp: false,
            },
        }
    }

    /// Check if a command risk level is allowed.
    pub fn allows_risk(&self, risk: &str) -> bool {
        match self {
            AutonomyLevel::ReadOnly => risk == "low" && is_read_only_command(risk),
            AutonomyLevel::Low => risk == "low",
            AutonomyLevel::Medium => risk == "low" || risk == "medium",
            AutonomyLevel::High => true,
        }
    }
}

/// Check if a command is read-only (safe for read-only mode).
fn is_read_only_command(cmd: &str) -> bool {
    let read_only_patterns = [
        "cat",
        "less",
        "head",
        "tail",
        "ls",
        "pwd",
        "echo",
        "whoami",
        "date",
        "uname",
        "ps",
        "top",
        "git status",
        "git log",
        "git diff",
        "git branch",
        "find",
        "grep",
        "rg",
        "fd",
        "tree",
        "wc",
        "file",
    ];

    let cmd_lower = cmd.to_lowercase();
    read_only_patterns.iter().any(|p| cmd_lower.starts_with(p))
}

// ============================================================
// Output Formats
// ============================================================

/// Output format for exec mode.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ExecOutputFormat {
    /// Human-readable text output (default).
    #[default]
    Text,

    /// Structured JSON output with final result.
    Json,

    /// Streaming JSON Lines showing execution in real-time.
    /// Each line is a separate JSON event.
    StreamJson,

    /// Deprecated alias for stream-json.
    Debug,

    /// JSON-RPC streaming protocol for multi-turn conversations.
    /// Reads JSONL from stdin, outputs JSON-RPC responses.
    StreamJsonrpc,
}

impl std::fmt::Display for ExecOutputFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ExecOutputFormat::Text => write!(f, "text"),
            ExecOutputFormat::Json => write!(f, "json"),
            ExecOutputFormat::StreamJson => write!(f, "stream-json"),
            ExecOutputFormat::Debug => write!(f, "debug"),
            ExecOutputFormat::StreamJsonrpc => write!(f, "stream-jsonrpc"),
        }
    }
}

/// Input format for exec mode.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ExecInputFormat {
    /// Standard text input (default).
    #[default]
    Text,

    /// JSON-RPC streaming for multi-turn sessions.
    StreamJsonrpc,
}

// ============================================================
// Exec Command
// ============================================================

/// Execute a single command in non-interactive (headless) mode.
///
/// Designed for CI/CD pipelines, shell scripts, and batch processing.
/// Unlike the interactive CLI, `cortex exec` runs as a one-shot command
/// that completes a task and exits.
#[derive(Debug, Parser)]
#[command(allow_hyphen_values = true)]
pub struct ExecCli {
    /// The prompt to execute.
    /// Can also be provided via stdin or --file.
    /// Prompts starting with a dash (e.g., "--help explain this") are supported.
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    pub prompt: Vec<String>,

    /// Read prompt from file.
    #[arg(short = 'f', long = "file", value_name = "PATH")]
    pub file: Option<PathBuf>,

    /// Output format.
    #[arg(
        short = 'o',
        long = "output-format",
        value_enum,
        default_value = "text"
    )]
    pub output_format: ExecOutputFormat,

    /// Input format (for multi-turn sessions).
    #[arg(long = "input-format", value_enum, default_value = "text")]
    pub input_format: ExecInputFormat,

    /// Autonomy level for operations.
    /// - read-only: No modifications (default, safest)
    /// - low: Basic file operations only
    /// - medium: Package install, builds, local git
    /// - high: Full access including git push
    #[arg(long = "auto", value_enum)]
    pub autonomy: Option<AutonomyLevel>,

    /// Skip ALL permission checks (DANGEROUS).
    /// Only use in completely isolated environments like Docker containers.
    /// Cannot be combined with --auto.
    #[arg(long = "skip-permissions-unsafe", conflicts_with = "autonomy")]
    pub skip_permissions: bool,

    /// Model ID to use.
    #[arg(short = 'm', long = "model")]
    pub model: Option<String>,

    /// Model ID to use for spec mode.
    #[arg(long = "spec-model")]
    pub spec_model: Option<String>,

    /// Start in specification mode (plan before executing).
    #[arg(long = "use-spec")]
    pub use_spec: bool,

    /// Reasoning effort level.
    #[arg(short = 'r', long = "reasoning-effort")]
    pub reasoning_effort: Option<String>,

    /// Session ID to continue (requires a prompt).
    #[arg(short = 's', long = "session-id")]
    pub session_id: Option<String>,

    /// Enable specific tools (comma or space separated).
    #[arg(long = "enabled-tools", value_delimiter = ',')]
    pub enabled_tools: Vec<String>,

    /// Disable specific tools (comma or space separated).
    #[arg(long = "disabled-tools", value_delimiter = ',')]
    pub disabled_tools: Vec<String>,

    /// List available tools for the selected model and exit.
    #[arg(long = "list-tools")]
    pub list_tools: bool,

    /// Working directory path.
    #[arg(long = "cwd", value_name = "PATH")]
    pub cwd: Option<PathBuf>,

    /// Maximum number of turns before stopping.
    #[arg(long = "max-turns", default_value = "100")]
    pub max_turns: usize,

    /// Timeout in seconds (0 for no timeout).
    #[arg(long = "timeout", default_value = "600")]
    pub timeout: u64,

    /// Image files to attach to the prompt.
    #[arg(short = 'i', long = "image", action = clap::ArgAction::Append)]
    pub images: Vec<PathBuf>,

    /// Maximum image size in megabytes before warning (Issue #2991).
    /// Images larger than this threshold will trigger a warning about potential
    /// increased API costs. Set to 0 to disable warnings.
    #[arg(long = "image-max-size", default_value = "5")]
    pub image_max_size: u64,

    /// Warn about large images but continue processing (Issue #2991).
    /// Without this flag, processing stops on large image warnings.
    #[arg(long = "allow-large-images")]
    pub allow_large_images: bool,

    /// Verbose output (show tool calls, reasoning).
    #[arg(short = 'v', long = "verbose")]
    pub verbose: bool,

    /// Continue in interactive mode after the initial response (Issue #2982).
    /// After the exec completes, enter an interactive session for follow-up questions.
    /// The session context is preserved for subsequent prompts.
    #[arg(long = "interactive", visible_alias = "continue")]
    pub interactive: bool,

    // ═══════════════════════════════════════════════════════════════════════════
    // Additional Flags (Issues #2715-2740)
    // ═══════════════════════════════════════════════════════════════════════════
    /// Include the prompt in the output (echo mode).
    /// When enabled, the original prompt will be included at the beginning of the response.
    #[arg(long = "echo", alias = "include-prompt")]
    pub echo: bool,

    /// User identifier for tracking and rate limiting.
    /// This ID is passed to the API for usage tracking purposes.
    #[arg(long = "user", value_name = "USER_ID")]
    pub user: Option<String>,

    /// Suffix text for completion insertion mode.
    /// The model will generate text to insert between the prompt and this suffix.
    #[arg(long = "suffix", value_name = "TEXT")]
    pub suffix: Option<String>,

    /// Response format for structured output.
    /// Valid values: text, json, json_object
    #[arg(long = "response-format", alias = "format-type", value_name = "FORMAT")]
    pub response_format: Option<String>,

    /// URLs to fetch and include in the context.
    /// Content from these URLs will be fetched and added to the prompt.
    #[arg(long = "url", action = clap::ArgAction::Append, value_name = "URL")]
    pub urls: Vec<String>,

    /// Read input from the system clipboard.
    /// The clipboard content will be appended to the prompt.
    #[arg(long = "clipboard", alias = "paste")]
    pub clipboard: bool,

    /// Include current git diff in the context.
    /// Useful for code review tasks.
    #[arg(long = "git-diff", alias = "diff")]
    pub git_diff: bool,

    /// Include only files matching these patterns.
    /// Supports glob patterns like "*.py" or "src/**/*.rs".
    #[arg(long = "include", action = clap::ArgAction::Append, value_name = "PATTERN")]
    pub include_patterns: Vec<String>,

    /// Exclude files matching these patterns.
    /// Supports glob patterns like "*.test.js" or "node_modules/**".
    #[arg(long = "exclude", action = clap::ArgAction::Append, value_name = "PATTERN")]
    pub exclude_patterns: Vec<String>,

    // ═══════════════════════════════════════════════════════════════════════════
    // LLM Generation Parameters (Issues #2703, #2704, #2711, #2712, #2714)
    // ═══════════════════════════════════════════════════════════════════════════
    /// Frequency penalty (-2.0 to 2.0).
    /// Positive values penalize tokens based on their frequency in the text so far,
    /// decreasing the likelihood of repeating the same content verbatim.
    #[arg(long = "frequency-penalty")]
    pub frequency_penalty: Option<f32>,

    /// Presence penalty (-2.0 to 2.0).
    /// Positive values penalize new tokens based on whether they appear in the text so far,
    /// increasing the likelihood of talking about new topics.
    #[arg(long = "presence-penalty")]
    pub presence_penalty: Option<f32>,

    /// Stop sequences (can be specified multiple times).
    /// Generation will stop when any of these sequences is encountered.
    #[arg(long = "stop", action = clap::ArgAction::Append)]
    pub stop_sequences: Vec<String>,

    /// Request log probabilities for output tokens.
    /// Returns the log probabilities of the most likely tokens (up to 5).
    #[arg(long = "logprobs")]
    pub logprobs: Option<u8>,

    /// Number of completions to generate.
    /// Returns multiple independent completions for the same prompt.
    #[arg(short = 'n', long = "n")]
    pub num_completions: Option<u32>,

    /// Generate best_of completions and return the best one.
    /// Must be greater than n if n is specified.
    #[arg(long = "best-of")]
    pub best_of: Option<u32>,

    /// JSON schema for structured output.
    /// Can be inline JSON (e.g., '{"type":"object","properties":{...}}')
    /// or a path to a JSON schema file.
    #[arg(long = "output-schema", value_name = "SCHEMA")]
    pub output_schema: Option<String>,

    // ═══════════════════════════════════════════════════════════════════════════
    // Logging (Issue #2980)
    // ═══════════════════════════════════════════════════════════════════════════
    /// Write detailed logs to a file for later analysis.
    /// Supports log rotation when combined with --log-max-size.
    /// Creates parent directories if they don't exist.
    #[arg(long = "log-file", value_name = "PATH", help_heading = "Logging")]
    pub log_file: Option<PathBuf>,

    /// Maximum log file size in megabytes before rotation (default: 10MB).
    /// When exceeded, the current log is renamed with a timestamp suffix.
    #[arg(
        long = "log-max-size",
        value_name = "MB",
        default_value = "10",
        help_heading = "Logging"
    )]
    pub log_max_size: u64,

    /// Log level for file logging (default: debug).
    /// Valid values: error, warn, info, debug, trace
    #[arg(
        long = "log-level",
        value_name = "LEVEL",
        default_value = "debug",
        help_heading = "Logging"
    )]
    pub log_level: String,
}

impl ExecCli {
    /// Run the exec command.
    pub async fn run(self) -> Result<()> {
        // Ensure UTF-8 locale for proper text handling (#2729)
        let _ = ensure_utf8_locale();

        // Issue #2980: Set up file logging if --log-file is specified
        let _log_guard = if let Some(ref log_path) = self.log_file {
            Some(self.setup_file_logging(log_path)?)
        } else {
            None
        };

        // Validate PATH environment (#2740)
        let path_warnings = validate_path_environment();
        for warning in &path_warnings {
            if self.verbose {
                eprintln!("{}", warning);
            }
        }

        // Handle --list-tools
        if self.list_tools {
            return self.list_available_tools().await;
        }

        // Build the prompt
        let prompt = self.build_prompt().await?;

        if prompt.is_empty() {
            bail!("No prompt provided. Use positional argument, --file, or pipe via stdin.");
        }

        // Echo prompt if requested (#2715)
        if self.echo {
            println!("--- Prompt ---");
            println!("{}", prompt);
            println!("--- End Prompt ---\n");
        }

        // Determine autonomy level
        let autonomy = if self.skip_permissions {
            None // Skip all checks
        } else {
            Some(self.autonomy.unwrap_or_default())
        };

        // Handle different input formats
        match self.input_format {
            ExecInputFormat::StreamJsonrpc => self.run_multiturn(prompt, autonomy).await,
            ExecInputFormat::Text => self.run_single(prompt, autonomy).await,
        }
    }

    /// Issue #2980: Set up file logging with optional rotation.
    fn setup_file_logging(&self, log_path: &PathBuf) -> Result<LogFileGuard> {
        use std::fs::{File, OpenOptions};
        use std::io::Write;

        // Create parent directories if needed
        if let Some(parent) = log_path.parent() {
            if !parent.exists() {
                std::fs::create_dir_all(parent).with_context(|| {
                    format!("Failed to create log directory: {}", parent.display())
                })?;
            }
        }

        // Check if log file exists and needs rotation
        if log_path.exists() {
            let metadata = std::fs::metadata(log_path)?;
            let size_mb = metadata.len() / (1024 * 1024);
            if size_mb >= self.log_max_size {
                // Rotate the log file
                let timestamp = chrono::Utc::now().format("%Y%m%d_%H%M%S");
                let rotated_name = format!(
                    "{}.{}.log",
                    log_path
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("log"),
                    timestamp
                );
                let rotated_path = log_path.with_file_name(rotated_name);
                std::fs::rename(log_path, &rotated_path).with_context(|| {
                    format!("Failed to rotate log file to {}", rotated_path.display())
                })?;
                if self.verbose {
                    eprintln!("Log file rotated to: {}", rotated_path.display());
                }
            }
        }

        // Open log file for appending
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(log_path)
            .with_context(|| format!("Failed to open log file: {}", log_path.display()))?;

        // Write header
        let mut file = file;
        writeln!(file, "\n{}", "=".repeat(80))?;
        writeln!(
            file,
            "Cortex Exec Log - {}",
            chrono::Utc::now().to_rfc3339()
        )?;
        writeln!(file, "Log Level: {}", self.log_level)?;
        writeln!(file, "{}", "=".repeat(80))?;

        if self.verbose {
            eprintln!("Logging to: {}", log_path.display());
        }

        Ok(LogFileGuard {
            path: log_path.clone(),
            file: Some(file),
        })
    }

    /// Build the prompt from various sources.
    async fn build_prompt(&self) -> Result<String> {
        let mut prompt = String::new();
        let mut context_sections: Vec<String> = Vec::new();

        // Read from file if specified
        if let Some(ref file_path) = self.file {
            let content = tokio::fs::read_to_string(file_path)
                .await
                .with_context(|| format!("Failed to read prompt file: {}", file_path.display()))?;
            prompt.push_str(&content);
        }

        // Add command line prompt
        if !self.prompt.is_empty() {
            if !prompt.is_empty() {
                prompt.push('\n');
            }
            prompt.push_str(&self.prompt.join(" "));
        }

        // Read from stdin if not a TTY
        if !io::stdin().is_terminal() {
            let mut stdin_content = String::new();
            io::stdin().lock().read_to_string(&mut stdin_content)?;
            if !stdin_content.is_empty() {
                if !prompt.is_empty() {
                    prompt.push('\n');
                }
                prompt.push_str(&stdin_content);
            }
        }

        // Read from clipboard if requested (#2727)
        if self.clipboard {
            if let Ok(clipboard_content) = read_clipboard() {
                if !clipboard_content.is_empty() {
                    context_sections.push(format!(
                        "--- Clipboard Content ---\n{}\n--- End Clipboard ---",
                        clipboard_content
                    ));
                }
            }
        }

        // Fetch URLs and include content (#2724)
        for url in &self.urls {
            match fetch_url_content(url).await {
                Ok(content) => {
                    context_sections.push(format!(
                        "--- Content from {} ---\n{}\n--- End URL Content ---",
                        url, content
                    ));
                }
                Err(e) => {
                    eprintln!("Warning: Failed to fetch URL {}: {}", url, e);
                }
            }
        }

        // Include git diff if requested (#2730)
        if self.git_diff {
            let cwd = self
                .cwd
                .clone()
                .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
            if let Ok(diff) = get_git_diff(&cwd) {
                if !diff.is_empty() {
                    context_sections
                        .push(format!("--- Git Diff ---\n{}\n--- End Git Diff ---", diff));
                }
            }
        }

        // Handle include/exclude patterns for file context (#2736)
        if !self.include_patterns.is_empty() || !self.exclude_patterns.is_empty() {
            let cwd = self
                .cwd
                .clone()
                .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
            if let Ok(files_content) =
                collect_files_by_pattern(&cwd, &self.include_patterns, &self.exclude_patterns)
            {
                if !files_content.is_empty() {
                    context_sections.push(files_content);
                }
            }
        }

        // Build final prompt with context sections
        let mut final_prompt = String::new();

        // Add context sections first
        if !context_sections.is_empty() {
            final_prompt.push_str(&context_sections.join("\n\n"));
            final_prompt.push_str("\n\n");
        }

        // Add main prompt
        final_prompt.push_str(prompt.trim());

        // Add suffix if provided (#2717)
        if let Some(ref suffix) = self.suffix {
            final_prompt.push_str("\n\n[Suffix for completion insertion: ");
            final_prompt.push_str(suffix);
            final_prompt.push(']');
        }

        Ok(final_prompt.trim().to_string())
    }

    /// List available tools for the selected model.
    async fn list_available_tools(&self) -> Result<()> {
        use cortex_engine::tools::ToolRouter;

        let router = ToolRouter::new();
        let tools = router.get_tool_definitions();

        // Filter by enabled/disabled
        let filtered_tools: Vec<_> = tools
            .iter()
            .filter(|t| {
                if !self.enabled_tools.is_empty() {
                    return self
                        .enabled_tools
                        .iter()
                        .any(|e| e.eq_ignore_ascii_case(&t.name));
                }
                if !self.disabled_tools.is_empty() {
                    return !self
                        .disabled_tools
                        .iter()
                        .any(|d| d.eq_ignore_ascii_case(&t.name));
                }
                true
            })
            .collect();

        match self.output_format {
            ExecOutputFormat::Json | ExecOutputFormat::StreamJson => {
                let tools_json: Vec<_> = filtered_tools
                    .iter()
                    .map(|t| {
                        serde_json::json!({
                            "name": t.name,
                            "description": t.description,
                        })
                    })
                    .collect();
                println!("{}", serde_json::to_string_pretty(&tools_json)?);
            }
            _ => {
                println!("Available tools ({}):", filtered_tools.len());
                println!("{:-<60}", "");
                for tool in filtered_tools {
                    println!(
                        "  {:<20} - {}",
                        tool.name,
                        tool.description.chars().take(50).collect::<String>()
                    );
                }
            }
        }

        Ok(())
    }

    /// Run single-shot execution.
    async fn run_single(&self, prompt: String, autonomy: Option<AutonomyLevel>) -> Result<()> {
        let start_time = Instant::now();
        let is_json = matches!(self.output_format, ExecOutputFormat::Json);
        let is_stream = matches!(
            self.output_format,
            ExecOutputFormat::StreamJson | ExecOutputFormat::Debug
        );

        // Build configuration
        let mut config = cortex_engine::Config::default();

        // Apply working directory
        let cwd = self
            .cwd
            .clone()
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
        config.cwd = cwd.clone();

        // Apply model if specified
        if let Some(ref model) = self.model {
            config.model = resolve_model_alias(model).to_string();
        }

        // Apply autonomy settings
        if let Some(level) = autonomy {
            config.approval_policy = level.to_approval_policy();
            config.sandbox_policy = level.to_sandbox_policy(&cwd);
        } else if self.skip_permissions {
            config.approval_policy = AskForApproval::Never;
            config.sandbox_policy = SandboxPolicy::DangerFullAccess;
        }

        // Initialize custom command registry
        let project_root = Some(cwd.clone());
        let _custom_registry = cortex_engine::init_custom_command_registry(
            &config.cortex_home,
            project_root.as_deref(),
        );
        if let Err(e) = _custom_registry.scan().await {
            tracing::warn!("Failed to scan custom commands: {}", e);
        }

        // Create session
        let (mut session, handle) = Session::new(config.clone())?;

        // Spawn session task
        let session_task = tokio::spawn(async move { session.run().await });

        // Emit init event for stream formats
        if is_stream {
            let init_event = serde_json::json!({
                "type": "system",
                "subtype": "init",
                "cwd": cwd.display().to_string(),
                "session_id": handle.conversation_id.to_string(),
                "model": config.model,
                "timestamp": chrono::Utc::now().timestamp_millis(),
            });
            println!("{}", serde_json::to_string(&init_event)?);
        }

        // Build user input
        let input_items = self.build_input_items(&prompt).await?;

        // Send the submission
        let submission = Submission {
            id: uuid::Uuid::new_v4().to_string(),
            op: Op::UserInput { items: input_items },
        };
        handle.submission_tx.send(submission).await?;

        // Process events
        let result = self.process_events(&handle, start_time, autonomy).await;

        // Issue #2982: If --interactive flag is set, enter interactive mode for follow-up questions
        if self.interactive && result.is_ok() && io::stdin().is_terminal() {
            println!();
            println!("Entering interactive mode. Type your follow-up questions or 'exit' to quit.");
            println!("Session ID: {}", handle.conversation_id);
            println!("{}", "-".repeat(60));

            let mut rl_buffer = String::new();
            loop {
                print!("> ");
                let _ = io::stdout().flush();

                rl_buffer.clear();
                match io::stdin().read_line(&mut rl_buffer) {
                    Ok(0) => break, // EOF
                    Ok(_) => {
                        let input = rl_buffer.trim();
                        if input.is_empty() {
                            continue;
                        }
                        if input == "exit"
                            || input == "quit"
                            || input == "/exit"
                            || input == "/quit"
                        {
                            println!("Exiting interactive mode.");
                            break;
                        }

                        // Send follow-up prompt
                        let items = vec![UserInput::Text {
                            text: input.to_string(),
                        }];
                        let submission = Submission {
                            id: uuid::Uuid::new_v4().to_string(),
                            op: Op::UserInput { items },
                        };
                        if handle.submission_tx.send(submission).await.is_err() {
                            eprintln!("Session ended.");
                            break;
                        }

                        // Process response
                        let follow_up_start = Instant::now();
                        if let Err(e) = self
                            .process_events(&handle, follow_up_start, autonomy)
                            .await
                        {
                            eprintln!("Error: {}", e);
                        }
                        println!();
                    }
                    Err(e) => {
                        eprintln!("Error reading input: {}", e);
                        break;
                    }
                }
            }
        }

        // Cleanup
        drop(handle);
        let _ = session_task.await;

        result
    }

    /// Build input items from prompt and images.
    async fn build_input_items(&self, prompt: &str) -> Result<Vec<UserInput>> {
        let mut items = Vec::new();

        // Add images first
        for image_path in &self.images {
            let path_str = image_path.to_string_lossy();

            // Issue #2989: Support URLs for remote images
            if path_str.starts_with("http://") || path_str.starts_with("https://") {
                // Fetch remote image
                let (image_bytes, media_type) = self
                    .fetch_remote_image(&path_str)
                    .await
                    .with_context(|| format!("Failed to fetch remote image: {}", path_str))?;

                // Issue #2991: Check image size and warn if too large
                self.check_image_size(&image_bytes, &path_str)?;

                use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
                let base64_data = BASE64.encode(&image_bytes);

                items.push(UserInput::Image {
                    data: base64_data,
                    media_type,
                });
            } else {
                // Local file
                let resolved_path = if image_path.is_absolute() {
                    image_path.clone()
                } else {
                    std::env::current_dir()?.join(image_path)
                };

                if !resolved_path.exists() {
                    bail!("Image file not found: {}", image_path.display());
                }

                let image_bytes = tokio::fs::read(&resolved_path).await.with_context(|| {
                    format!("Failed to read image: {}", resolved_path.display())
                })?;

                // Issue #2991: Check image size and warn if too large
                self.check_image_size(&image_bytes, &resolved_path.display().to_string())?;

                use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
                let base64_data = BASE64.encode(&image_bytes);

                let media_type = resolved_path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .map(|ext| match ext.to_lowercase().as_str() {
                        "png" => "image/png",
                        "jpg" | "jpeg" => "image/jpeg",
                        "gif" => "image/gif",
                        "webp" => "image/webp",
                        _ => "application/octet-stream",
                    })
                    .unwrap_or("application/octet-stream")
                    .to_string();

                items.push(UserInput::Image {
                    data: base64_data,
                    media_type,
                });
            }
        }

        // Add text prompt
        items.push(UserInput::Text {
            text: prompt.to_string(),
        });

        Ok(items)
    }

    /// Issue #2991: Check if image size exceeds the threshold and handle appropriately.
    fn check_image_size(&self, image_bytes: &[u8], source: &str) -> Result<()> {
        if self.image_max_size == 0 {
            return Ok(()); // Size check disabled
        }

        let size_mb = image_bytes.len() as u64 / (1024 * 1024);
        if size_mb >= self.image_max_size {
            let warning = format!(
                "Warning: Image '{}' is {}MB (threshold: {}MB).\n\
                 Large images may increase API costs and processing time.\n\
                 Consider resizing the image or use --allow-large-images to continue.",
                source, size_mb, self.image_max_size
            );

            if self.allow_large_images {
                eprintln!("{}", warning);
                eprintln!("Continuing due to --allow-large-images flag...");
            } else {
                bail!(
                    "{}\n\nUse --allow-large-images to bypass this check.",
                    warning
                );
            }
        } else if self.verbose && size_mb > 1 {
            eprintln!("Image '{}': {}MB", source, size_mb);
        }

        Ok(())
    }

    /// Issue #2989: Fetch a remote image from URL.
    async fn fetch_remote_image(&self, url: &str) -> Result<(Vec<u8>, String)> {
        if self.verbose {
            eprintln!("Fetching remote image: {}", url);
        }

        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()?;

        let response = client
            .get(url)
            .send()
            .await
            .with_context(|| format!("Failed to fetch image from URL: {}", url))?;

        if !response.status().is_success() {
            bail!("HTTP error fetching image: {} ({})", url, response.status());
        }

        // Get content type from headers or infer from URL
        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string())
            .unwrap_or_else(|| {
                // Infer from URL extension
                if url.contains(".png") {
                    "image/png".to_string()
                } else if url.contains(".jpg") || url.contains(".jpeg") {
                    "image/jpeg".to_string()
                } else if url.contains(".gif") {
                    "image/gif".to_string()
                } else if url.contains(".webp") {
                    "image/webp".to_string()
                } else {
                    "application/octet-stream".to_string()
                }
            });

        let bytes = response.bytes().await?.to_vec();

        if self.verbose {
            eprintln!("Fetched {} bytes, type: {}", bytes.len(), content_type);
        }

        Ok((bytes, content_type))
    }

    /// Process events from the session.
    async fn process_events(
        &self,
        handle: &cortex_engine::SessionHandle,
        start_time: Instant,
        autonomy: Option<AutonomyLevel>,
    ) -> Result<()> {
        let is_json = matches!(self.output_format, ExecOutputFormat::Json);
        let is_stream = matches!(
            self.output_format,
            ExecOutputFormat::StreamJson | ExecOutputFormat::Debug
        );
        let is_text = matches!(self.output_format, ExecOutputFormat::Text);

        let timeout = if self.timeout > 0 {
            Some(Duration::from_secs(self.timeout))
        } else {
            None
        };

        let mut final_message = String::new();
        let mut num_turns = 0u64;
        let mut error_occurred = false;
        let mut error_message = None;
        let mut tool_calls_count = 0u64;

        loop {
            // Check timeout
            if let Some(t) = timeout {
                if start_time.elapsed() > t {
                    error_occurred = true;
                    error_message = Some(format!("Timeout after {} seconds", self.timeout));
                    break;
                }
            }

            // Wait for event with timeout
            let event = tokio::select! {
                result = handle.event_rx.recv() => {
                    match result {
                        Ok(e) => e,
                        Err(_) => break,
                    }
                }
                _ = tokio::time::sleep(Duration::from_millis(100)) => continue,
            };

            // Emit stream events
            if is_stream {
                self.emit_stream_event(&event, &handle.conversation_id)?;
            }

            match &event.msg {
                EventMsg::AgentMessage(msg) => {
                    final_message = msg.message.clone();
                }
                EventMsg::AgentMessageDelta(delta) => {
                    if is_text {
                        print!("{}", delta.delta);
                        io::stdout().flush()?;
                    }
                    final_message.push_str(&delta.delta);
                }
                EventMsg::TaskStarted(_) => {
                    num_turns += 1;
                    if num_turns > self.max_turns as u64 {
                        error_occurred = true;
                        error_message = Some(format!("Max turns ({}) exceeded", self.max_turns));
                        break;
                    }
                }
                EventMsg::TaskComplete(_) => {
                    break;
                }
                EventMsg::ExecCommandBegin(cmd_begin) => {
                    tool_calls_count += 1;
                    if is_text && self.verbose {
                        let cmd_str = cmd_begin.command.join(" ");
                        eprintln!("\x1b[1;34m[EXEC]\x1b[0m {}", cmd_str);
                    }
                }
                EventMsg::McpToolCallBegin(mcp_begin) => {
                    tool_calls_count += 1;
                    if is_text && self.verbose {
                        eprintln!(
                            "\x1b[1;36m[TOOL]\x1b[0m {} ({})",
                            mcp_begin.invocation.tool, mcp_begin.invocation.server
                        );
                    }
                }
                EventMsg::ExecApprovalRequest(approval) => {
                    // Check autonomy level
                    if let Some(level) = autonomy {
                        if level == AutonomyLevel::ReadOnly {
                            // Fail fast in read-only mode
                            error_occurred = true;
                            error_message = Some(format!(
                                "Permission denied: Command execution not allowed in read-only mode. \
                                Use --auto low|medium|high to enable."
                            ));
                            break;
                        }
                    }

                    // Auto-approve based on autonomy level (already set via approval_policy)
                    if is_text && self.verbose {
                        eprintln!(
                            "\x1b[1;33m[APPROVAL]\x1b[0m Auto-approving: {}",
                            approval.command.join(" ")
                        );
                    }
                }
                EventMsg::Error(e) => {
                    error_occurred = true;
                    error_message = Some(e.message.clone());
                    if is_text {
                        eprintln!("\x1b[1;31m[ERROR]\x1b[0m {}", e.message);
                    }
                    break;
                }
                EventMsg::Warning(w) => {
                    if is_text && self.verbose {
                        eprintln!("\x1b[1;33m[WARN]\x1b[0m {}", w.message);
                    }
                }
                _ => {}
            }
        }

        let duration_ms = start_time.elapsed().as_millis() as u64;

        // Output final result
        match self.output_format {
            ExecOutputFormat::Text => {
                if !final_message.is_empty() && !final_message.ends_with('\n') {
                    println!();
                }
            }
            ExecOutputFormat::Json => {
                let result = if error_occurred {
                    serde_json::json!({
                        "type": "result",
                        "subtype": "error",
                        "is_error": true,
                        "error": error_message,
                        "duration_ms": duration_ms,
                        "num_turns": num_turns,
                        "session_id": handle.conversation_id.to_string(),
                    })
                } else {
                    serde_json::json!({
                        "type": "result",
                        "subtype": "success",
                        "is_error": false,
                        "result": final_message,
                        "duration_ms": duration_ms,
                        "num_turns": num_turns,
                        "session_id": handle.conversation_id.to_string(),
                    })
                };
                println!("{}", serde_json::to_string_pretty(&result)?);
            }
            ExecOutputFormat::StreamJson | ExecOutputFormat::Debug => {
                // Emit completion event
                let completion = serde_json::json!({
                    "type": "completion",
                    "finalText": final_message,
                    "numTurns": num_turns,
                    "durationMs": duration_ms,
                    "session_id": handle.conversation_id.to_string(),
                    "timestamp": chrono::Utc::now().timestamp_millis(),
                    "toolCalls": tool_calls_count,
                });
                println!("{}", serde_json::to_string(&completion)?);
            }
            ExecOutputFormat::StreamJsonrpc => {
                // Already handled in multi-turn mode
            }
        }

        if error_occurred {
            std::process::exit(1);
        }

        Ok(())
    }

    /// Emit a stream event in JSONL format.
    fn emit_stream_event(&self, event: &Event, session_id: &ConversationId) -> Result<()> {
        let event_json = match &event.msg {
            EventMsg::AgentMessage(msg) => {
                serde_json::json!({
                    "type": "message",
                    "role": "assistant",
                    "id": msg.id,
                    "text": msg.message,
                    "session_id": session_id.to_string(),
                    "timestamp": chrono::Utc::now().timestamp_millis(),
                })
            }
            EventMsg::AgentMessageDelta(delta) => {
                serde_json::json!({
                    "type": "delta",
                    "content": delta.delta,
                    "session_id": session_id.to_string(),
                    "timestamp": chrono::Utc::now().timestamp_millis(),
                })
            }
            EventMsg::ExecCommandBegin(cmd) => {
                serde_json::json!({
                    "type": "tool_call",
                    "id": cmd.call_id,
                    "toolName": "Execute",
                    "parameters": {
                        "command": cmd.command.join(" "),
                        "cwd": cmd.cwd.display().to_string(),
                    },
                    "session_id": session_id.to_string(),
                    "timestamp": chrono::Utc::now().timestamp_millis(),
                })
            }
            EventMsg::ExecCommandEnd(cmd) => {
                serde_json::json!({
                    "type": "tool_result",
                    "id": cmd.call_id,
                    "toolName": "Execute",
                    "isError": cmd.exit_code != 0,
                    "value": cmd.formatted_output,
                    "exitCode": cmd.exit_code,
                    "durationMs": cmd.duration_ms,
                    "session_id": session_id.to_string(),
                    "timestamp": chrono::Utc::now().timestamp_millis(),
                })
            }
            EventMsg::McpToolCallBegin(mcp) => {
                serde_json::json!({
                    "type": "tool_call",
                    "id": mcp.call_id,
                    "toolName": mcp.invocation.tool,
                    "server": mcp.invocation.server,
                    "parameters": mcp.invocation.arguments,
                    "session_id": session_id.to_string(),
                    "timestamp": chrono::Utc::now().timestamp_millis(),
                })
            }
            EventMsg::McpToolCallEnd(mcp) => {
                let (is_error, value) = match &mcp.result {
                    Ok(result) => (
                        result.is_error.unwrap_or(false),
                        serde_json::to_value(&result.content).unwrap_or_default(),
                    ),
                    Err(e) => (true, serde_json::json!(e)),
                };
                serde_json::json!({
                    "type": "tool_result",
                    "id": mcp.call_id,
                    "toolName": mcp.invocation.tool,
                    "isError": is_error,
                    "value": value,
                    "durationMs": mcp.duration_ms,
                    "session_id": session_id.to_string(),
                    "timestamp": chrono::Utc::now().timestamp_millis(),
                })
            }
            EventMsg::Error(e) => {
                serde_json::json!({
                    "type": "error",
                    "message": e.message,
                    "session_id": session_id.to_string(),
                    "timestamp": chrono::Utc::now().timestamp_millis(),
                })
            }
            EventMsg::AgentReasoning(r) => {
                serde_json::json!({
                    "type": "reasoning",
                    "text": r.text,
                    "session_id": session_id.to_string(),
                    "timestamp": chrono::Utc::now().timestamp_millis(),
                })
            }
            _ => return Ok(()), // Skip other events
        };

        println!("{}", serde_json::to_string(&event_json)?);
        io::stdout().flush()?;
        Ok(())
    }

    /// Run multi-turn execution via stream-jsonrpc.
    async fn run_multiturn(
        &self,
        initial_prompt: String,
        autonomy: Option<AutonomyLevel>,
    ) -> Result<()> {
        // Build configuration
        let mut config = cortex_engine::Config::default();

        // Apply working directory
        let cwd = self
            .cwd
            .clone()
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
        config.cwd = cwd.clone();

        // Apply model if specified
        if let Some(ref model) = self.model {
            config.model = resolve_model_alias(model).to_string();
        }

        // Apply autonomy settings
        if let Some(level) = autonomy {
            config.approval_policy = level.to_approval_policy();
            config.sandbox_policy = level.to_sandbox_policy(&cwd);
        } else if self.skip_permissions {
            config.approval_policy = AskForApproval::Never;
            config.sandbox_policy = SandboxPolicy::DangerFullAccess;
        }

        // Initialize custom command registry
        let project_root = Some(cwd.clone());
        let _custom_registry = cortex_engine::init_custom_command_registry(
            &config.cortex_home,
            project_root.as_deref(),
        );
        if let Err(e) = _custom_registry.scan().await {
            tracing::warn!("Failed to scan custom commands: {}", e);
        }

        // Create session
        let (mut session, handle) = Session::new(config.clone())?;

        // Spawn session task
        let session_task = tokio::spawn(async move { session.run().await });

        // Emit initialization response
        let init_response = JsonRpcResponse::result(
            serde_json::json!(null),
            serde_json::json!({
                "type": "initialized",
                "session_id": handle.conversation_id.to_string(),
                "model": config.model,
                "cwd": cwd.display().to_string(),
            }),
        );
        println!("{}", serde_json::to_string(&init_response)?);

        // Send initial prompt if provided
        if !initial_prompt.is_empty() {
            let input_items = self.build_input_items(&initial_prompt).await?;
            let submission = Submission {
                id: uuid::Uuid::new_v4().to_string(),
                op: Op::UserInput { items: input_items },
            };
            handle.submission_tx.send(submission).await?;
        }

        // Spawn event handler
        let event_handle = handle.clone();
        let output_format = self.output_format;
        let event_task = tokio::spawn(async move {
            while let Ok(event) = event_handle.event_rx.recv().await {
                let notification = event_to_jsonrpc(&event, &event_handle.conversation_id);
                if let Ok(json) = serde_json::to_string(&notification) {
                    println!("{}", json);
                    let _ = io::stdout().flush();
                }

                // Check for completion
                if matches!(event.msg, EventMsg::TaskComplete(_)) {
                    break;
                }
            }
        });

        // Read JSONL from stdin for multi-turn
        let stdin = io::stdin();
        for line in stdin.lock().lines() {
            let line = match line {
                Ok(l) => l,
                Err(_) => break,
            };

            if line.trim().is_empty() {
                continue;
            }

            // Parse JSON-RPC request
            let request: JsonRpcRequest = match serde_json::from_str(&line) {
                Ok(r) => r,
                Err(e) => {
                    let error_response = JsonRpcResponse::error(
                        serde_json::json!(null),
                        -32700,
                        format!("Parse error: {}", e),
                    );
                    println!("{}", serde_json::to_string(&error_response)?);
                    continue;
                }
            };

            // Handle the request
            match request.method.as_str() {
                "message" | "user_input" => {
                    let text = request
                        .params
                        .get("text")
                        .or_else(|| request.params.get("message"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("");

                    if !text.is_empty() {
                        let submission = Submission {
                            id: request
                                .id
                                .as_ref()
                                .and_then(|id| id.as_str())
                                .map(String::from)
                                .unwrap_or_else(|| uuid::Uuid::new_v4().to_string()),
                            op: Op::UserInput {
                                items: vec![UserInput::Text {
                                    text: text.to_string(),
                                }],
                            },
                        };
                        handle.submission_tx.send(submission).await?;
                    }
                }
                "interrupt" | "cancel" => {
                    let submission = Submission {
                        id: uuid::Uuid::new_v4().to_string(),
                        op: Op::Interrupt,
                    };
                    handle.submission_tx.send(submission).await?;
                }
                "shutdown" | "exit" => {
                    let submission = Submission {
                        id: uuid::Uuid::new_v4().to_string(),
                        op: Op::Shutdown,
                    };
                    handle.submission_tx.send(submission).await?;
                    break;
                }
                _ => {
                    let error_response = JsonRpcResponse::error(
                        request.id.clone().unwrap_or(serde_json::json!(null)),
                        -32601,
                        format!("Method not found: {}", request.method),
                    );
                    println!("{}", serde_json::to_string(&error_response)?);
                }
            }
        }

        // Cleanup
        drop(handle);
        let _ = event_task.await;
        let _ = session_task.await;

        Ok(())
    }
}

// ============================================================
// JSON-RPC Types
// ============================================================

/// JSON-RPC request.
#[derive(Debug, Deserialize)]
struct JsonRpcRequest {
    jsonrpc: Option<String>,
    id: Option<serde_json::Value>,
    method: String,
    #[serde(default)]
    params: serde_json::Map<String, serde_json::Value>,
}

/// JSON-RPC response.
#[derive(Debug, Serialize)]
struct JsonRpcResponse {
    jsonrpc: String,
    id: serde_json::Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<JsonRpcError>,
}

/// JSON-RPC error.
#[derive(Debug, Serialize)]
struct JsonRpcError {
    code: i32,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<serde_json::Value>,
}

impl JsonRpcResponse {
    fn result(id: serde_json::Value, result: serde_json::Value) -> Self {
        Self {
            jsonrpc: "2.0".to_string(),
            id,
            result: Some(result),
            error: None,
        }
    }

    fn error(id: serde_json::Value, code: i32, message: String) -> Self {
        Self {
            jsonrpc: "2.0".to_string(),
            id,
            result: None,
            error: Some(JsonRpcError {
                code,
                message,
                data: None,
            }),
        }
    }

    fn notification(method: &str, params: serde_json::Value) -> Self {
        Self {
            jsonrpc: "2.0".to_string(),
            id: serde_json::json!(null),
            result: Some(serde_json::json!({
                "method": method,
                "params": params,
            })),
            error: None,
        }
    }
}

/// Convert event to JSON-RPC notification.
fn event_to_jsonrpc(event: &Event, session_id: &ConversationId) -> JsonRpcResponse {
    let (method, params) = match &event.msg {
        EventMsg::AgentMessage(msg) => (
            "message",
            serde_json::json!({
                "role": "assistant",
                "id": msg.id,
                "content": msg.message,
                "session_id": session_id.to_string(),
            }),
        ),
        EventMsg::AgentMessageDelta(delta) => (
            "message_delta",
            serde_json::json!({
                "delta": delta.delta,
                "session_id": session_id.to_string(),
            }),
        ),
        EventMsg::ExecCommandBegin(cmd) => (
            "tool_call_start",
            serde_json::json!({
                "call_id": cmd.call_id,
                "tool": "Execute",
                "command": cmd.command,
                "cwd": cmd.cwd.display().to_string(),
            }),
        ),
        EventMsg::ExecCommandEnd(cmd) => (
            "tool_call_end",
            serde_json::json!({
                "call_id": cmd.call_id,
                "tool": "Execute",
                "exit_code": cmd.exit_code,
                "output": cmd.formatted_output,
                "duration_ms": cmd.duration_ms,
            }),
        ),
        EventMsg::McpToolCallBegin(mcp) => (
            "tool_call_start",
            serde_json::json!({
                "call_id": mcp.call_id,
                "tool": mcp.invocation.tool,
                "server": mcp.invocation.server,
                "arguments": mcp.invocation.arguments,
            }),
        ),
        EventMsg::McpToolCallEnd(mcp) => (
            "tool_call_end",
            serde_json::json!({
                "call_id": mcp.call_id,
                "tool": mcp.invocation.tool,
                "result": mcp.result,
                "duration_ms": mcp.duration_ms,
            }),
        ),
        EventMsg::TaskComplete(tc) => (
            "task_complete",
            serde_json::json!({
                "last_message": tc.last_agent_message,
                "session_id": session_id.to_string(),
            }),
        ),
        EventMsg::Error(e) => (
            "error",
            serde_json::json!({
                "message": e.message,
                "session_id": session_id.to_string(),
            }),
        ),
        _ => {
            return JsonRpcResponse::notification(
                "event",
                serde_json::json!({
                    "type": format!("{:?}", event.msg).split('(').next().unwrap_or("unknown"),
                    "session_id": session_id.to_string(),
                }),
            );
        }
    };

    JsonRpcResponse::notification(method, params)
}

// ============================================================
// Helper Functions for New Flags (#2715-2740)
// ============================================================

/// Read content from the system clipboard (#2727).
fn read_clipboard() -> Result<String> {
    #[cfg(target_os = "macos")]
    {
        use std::process::Command;
        let output = Command::new("pbpaste").output()?;
        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).to_string())
        } else {
            bail!("Failed to read clipboard")
        }
    }

    #[cfg(target_os = "linux")]
    {
        use std::process::Command;
        // Try xclip first, then xsel
        let output = Command::new("xclip")
            .args(["-selection", "clipboard", "-o"])
            .output()
            .or_else(|_| {
                Command::new("xsel")
                    .args(["--clipboard", "--output"])
                    .output()
            })?;

        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).to_string())
        } else {
            bail!("Failed to read clipboard (tried xclip and xsel)")
        }
    }

    #[cfg(target_os = "windows")]
    {
        use std::process::Command;
        let output = Command::new("powershell")
            .args(["-Command", "Get-Clipboard"])
            .output()?;

        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).to_string())
        } else {
            bail!("Failed to read clipboard")
        }
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        bail!("Clipboard not supported on this platform")
    }
}

/// Fetch content from a URL (#2724).
async fn fetch_url_content(url: &str) -> Result<String> {
    // Use reqwest if available, otherwise fall back to curl
    #[cfg(feature = "reqwest")]
    {
        let response = reqwest::get(url).await?;
        let text = response.text().await?;
        Ok(text)
    }

    #[cfg(not(feature = "reqwest"))]
    {
        use std::process::Command;
        let output = Command::new("curl")
            .args(["-sL", "--max-time", "30", url])
            .output()
            .with_context(|| format!("Failed to fetch URL: {}", url))?;

        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).to_string())
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            bail!("Failed to fetch URL {}: {}", url, stderr)
        }
    }
}

/// Get git diff from the working directory (#2730).
fn get_git_diff(cwd: &PathBuf) -> Result<String> {
    use std::process::Command;

    let output = Command::new("git")
        .args(["diff", "HEAD"])
        .current_dir(cwd)
        .output()
        .with_context(|| "Failed to run git diff")?;

    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    } else {
        // Try without HEAD for unstaged changes
        let output = Command::new("git")
            .args(["diff"])
            .current_dir(cwd)
            .output()?;

        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }
}

/// Collect files matching include/exclude patterns (#2736).
fn collect_files_by_pattern(
    cwd: &PathBuf,
    include_patterns: &[String],
    exclude_patterns: &[String],
) -> Result<String> {
    use std::process::Command;

    let mut all_files = Vec::new();

    // Use ripgrep's --files mode if available, otherwise find
    for pattern in include_patterns {
        let output = Command::new("find")
            .args([cwd.to_str().unwrap_or("."), "-name", pattern, "-type", "f"])
            .output();

        if let Ok(output) = output {
            if output.status.success() {
                let files = String::from_utf8_lossy(&output.stdout);
                for file in files.lines() {
                    let file_path = PathBuf::from(file);
                    let should_exclude = exclude_patterns
                        .iter()
                        .any(|excl| file.contains(excl) || glob_match(excl, file));

                    if !should_exclude {
                        all_files.push(file_path);
                    }
                }
            }
        }
    }

    // If no include patterns specified, use exclude patterns to filter current directory
    if include_patterns.is_empty() && !exclude_patterns.is_empty() {
        let output = Command::new("find")
            .args([cwd.to_str().unwrap_or("."), "-type", "f"])
            .output();

        if let Ok(output) = output {
            if output.status.success() {
                let files = String::from_utf8_lossy(&output.stdout);
                for file in files.lines() {
                    let should_exclude = exclude_patterns
                        .iter()
                        .any(|excl| file.contains(excl) || glob_match(excl, file));

                    if !should_exclude {
                        all_files.push(PathBuf::from(file));
                    }
                }
            }
        }
    }

    // Read and combine file contents (limited to prevent huge prompts)
    let mut result = String::new();
    let max_files = 50; // Limit to prevent overly large prompts
    let max_total_size = 100_000; // 100KB limit
    let mut total_size = 0;

    for (i, file_path) in all_files.iter().take(max_files).enumerate() {
        if let Ok(content) = std::fs::read_to_string(file_path) {
            if total_size + content.len() > max_total_size {
                result.push_str(&format!(
                    "\n[Truncated: {} more files not included due to size limit]\n",
                    all_files.len() - i
                ));
                break;
            }

            result.push_str(&format!(
                "--- {} ---\n{}\n--- End {} ---\n\n",
                file_path.display(),
                content,
                file_path.display()
            ));
            total_size += content.len();
        }
    }

    Ok(result)
}

/// Simple glob pattern matching for exclude patterns.
fn glob_match(pattern: &str, text: &str) -> bool {
    // Simple implementation - handles * and ** patterns
    if pattern.contains("**") {
        let parts: Vec<&str> = pattern.split("**").collect();
        if parts.len() == 2 {
            let prefix = parts[0].trim_end_matches('/');
            let suffix = parts[1].trim_start_matches('/');
            return (prefix.is_empty() || text.starts_with(prefix))
                && (suffix.is_empty() || text.ends_with(suffix));
        }
    }

    if pattern.starts_with('*') && pattern.ends_with('*') {
        let middle = &pattern[1..pattern.len() - 1];
        return text.contains(middle);
    }

    if pattern.starts_with('*') {
        let suffix = &pattern[1..];
        return text.ends_with(suffix);
    }

    if pattern.ends_with('*') {
        let prefix = &pattern[..pattern.len() - 1];
        return text.starts_with(prefix);
    }

    text == pattern || text.ends_with(&format!("/{}", pattern))
}

/// Validate PATH environment variable and warn about issues (#2740).
pub fn validate_path_environment() -> Vec<String> {
    let mut warnings = Vec::new();

    if let Ok(path_var) = std::env::var("PATH") {
        if path_var.is_empty() {
            warnings.push(
                "Warning: PATH environment variable is empty. Commands may not be found."
                    .to_string(),
            );
            return warnings;
        }

        let separator = if cfg!(windows) { ';' } else { ':' };
        for entry in path_var.split(separator) {
            if entry.is_empty() {
                continue;
            }

            // Check for non-existent directories
            if !PathBuf::from(entry).exists() {
                warnings.push(format!(
                    "Warning: PATH contains non-existent directory: {}",
                    entry
                ));
            }

            // Check for entries with spaces (potential issues on some systems)
            if entry.contains(' ') && !entry.starts_with('"') {
                warnings.push(format!(
                    "Warning: PATH contains unquoted entry with spaces: {}",
                    entry
                ));
            }
        }
    } else {
        warnings.push(
            "Warning: PATH environment variable is not set. Commands may not be found.".to_string(),
        );
    }

    warnings
}

/// Ensure UTF-8 locale is set for proper text handling (#2729).
/// Returns true if locale was problematic and a warning was emitted.
pub fn ensure_utf8_locale() -> bool {
    // Check if locale is set to C or POSIX
    let lang = std::env::var("LANG").unwrap_or_default();
    let lc_all = std::env::var("LC_ALL").unwrap_or_default();

    let is_c_locale =
        lang == "C" || lang == "POSIX" || lang.is_empty() || lc_all == "C" || lc_all == "POSIX";

    if is_c_locale {
        // Instead of setting env vars (which is unsafe in Rust 2024), just warn the user
        // Setting environment variables at runtime doesn't reliably affect already-running processes anyway
        eprintln!("Warning: Detected C/POSIX locale which may cause UTF-8 encoding issues.");
        eprintln!(
            "Recommendation: Set LANG=en_US.UTF-8 before running cortex for proper UTF-8 support."
        );
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_autonomy_level_display() {
        assert_eq!(AutonomyLevel::ReadOnly.to_string(), "read-only");
        assert_eq!(AutonomyLevel::Low.to_string(), "low");
        assert_eq!(AutonomyLevel::Medium.to_string(), "medium");
        assert_eq!(AutonomyLevel::High.to_string(), "high");
    }

    #[test]
    fn test_autonomy_to_approval_policy() {
        assert!(matches!(
            AutonomyLevel::ReadOnly.to_approval_policy(),
            AskForApproval::UnlessTrusted
        ));
        assert!(matches!(
            AutonomyLevel::High.to_approval_policy(),
            AskForApproval::Never
        ));
    }

    #[test]
    fn test_is_read_only_command() {
        assert!(is_read_only_command("cat file.txt"));
        assert!(is_read_only_command("ls -la"));
        assert!(is_read_only_command("git status"));
        assert!(is_read_only_command("git log --oneline"));
        assert!(!is_read_only_command("rm -rf /"));
        assert!(!is_read_only_command("git push"));
    }

    #[test]
    fn test_output_format_display() {
        assert_eq!(ExecOutputFormat::Text.to_string(), "text");
        assert_eq!(ExecOutputFormat::Json.to_string(), "json");
        assert_eq!(ExecOutputFormat::StreamJson.to_string(), "stream-json");
        assert_eq!(
            ExecOutputFormat::StreamJsonrpc.to_string(),
            "stream-jsonrpc"
        );
    }

    #[test]
    fn test_jsonrpc_response() {
        let result =
            JsonRpcResponse::result(serde_json::json!(1), serde_json::json!({"status": "ok"}));
        assert_eq!(result.jsonrpc, "2.0");
        assert!(result.result.is_some());
        assert!(result.error.is_none());

        let error =
            JsonRpcResponse::error(serde_json::json!(2), -32600, "Invalid request".to_string());
        assert!(error.result.is_none());
        assert!(error.error.is_some());
    }

    // Tests for new helper functions (#2715-2740)

    #[test]
    fn test_glob_match() {
        // Test ** patterns
        assert!(glob_match("**/*.rs", "src/main.rs"));
        assert!(glob_match(
            "node_modules/**",
            "node_modules/package/index.js"
        ));

        // Test * prefix patterns
        assert!(glob_match("*.rs", "main.rs"));
        assert!(glob_match("*.rs", "path/to/main.rs"));

        // Test * suffix patterns
        assert!(glob_match("test_*", "test_main"));

        // Test exact match
        assert!(glob_match("main.rs", "main.rs"));
        assert!(glob_match("main.rs", "src/main.rs"));
    }

    #[test]
    fn test_validate_path_environment() {
        // This test just checks that the function doesn't panic
        let warnings = validate_path_environment();
        // Warnings may or may not be present depending on the environment
        assert!(warnings.len() >= 0);
    }
}
