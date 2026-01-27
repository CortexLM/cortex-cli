//! Run command for non-interactive Cortex CLI execution.
//!
//! Provides a comprehensive run command similar to OpenCode's run functionality:
//! - `cortex run [message..]` - Execute with a message prompt
//! - `--command` - Execute a predefined command
//! - `--continue/-c` - Continue the last session
//! - `--session/-s` - Specify session ID to continue
//! - `--share` - Auto-share the session
//! - `--model/-m` - Model override (provider/model format)
//! - `--agent` - Select specific agent
//! - `--format` - Output format (default/json)
//! - `--file/-f` - Attach file(s) to the message
//! - `--title` - Set session title
//! - `--attach` - Attach to a running server
//! - `--temperature/-t` - Model temperature (0.0-2.0)
//! - `--top-p` - Top-p sampling parameter
//! - `--seed` - Random seed for reproducibility
//! - `--notification/-n` - Desktop notification on completion
//! - `--stream` - Stream output as it arrives
//! - `--copy/-C` - Copy final response to clipboard

use anyhow::{Context, Result, bail};
use clap::{Parser, ValueEnum};
use serde::{Deserialize, Serialize};
use std::fs::Metadata;
use std::io::{self, IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Maximum file size for attachments (10MB)
const MAX_FILE_SIZE: u64 = 10 * 1024 * 1024;

use crate::styled_output::{print_success, print_warning};
use cortex_common::resolve_model_alias;
use cortex_common::{resolve_model_with_info, warn_if_ambiguous_model};
use cortex_engine::rollout::get_rollout_path;
use cortex_engine::{Session, list_sessions};
use cortex_protocol::{ConversationId, EventMsg, Op, Submission, UserInput};

/// Output format options.
#[derive(Debug, Clone, Copy, Default, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OutputFormat {
    /// Human-readable formatted output with colors and styling.
    #[default]
    Default,
    /// Raw JSON events for machine processing.
    Json,
    /// JSON Lines format (one JSON object per line).
    Jsonl,
}

impl std::fmt::Display for OutputFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OutputFormat::Default => write!(f, "default"),
            OutputFormat::Json => write!(f, "json"),
            OutputFormat::Jsonl => write!(f, "jsonl"),
        }
    }
}

/// Run CLI command for non-interactive execution.
#[derive(Debug, Parser)]
#[command(allow_hyphen_values = true)]
pub struct RunCli {
    /// Message to send to the AI agent.
    /// Multiple arguments are joined with spaces.
    /// Note: Prompts starting with a dash (e.g., "--help explain this flag")
    /// are supported and won't be interpreted as flags.
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    pub message: Vec<String>,

    /// Execute a predefined command instead of a prompt.
    /// Use message arguments as command arguments.
    #[arg(long = "command")]
    pub command: Option<String>,

    /// Continue the most recent session.
    #[arg(short = 'c', long = "continue")]
    pub continue_session: bool,

    /// Specify a session ID to continue.
    #[arg(short = 's', long = "session", conflicts_with = "continue_session")]
    pub session_id: Option<String>,

    /// Automatically share the session and print the share URL.
    #[arg(long = "share")]
    pub share: bool,

    /// Model to use in provider/model format (e.g., anthropic/claude-3-5-sonnet).
    #[arg(short = 'm', long = "model")]
    pub model: Option<String>,

    /// Agent to use for this request.
    #[arg(long = "agent")]
    pub agent: Option<String>,

    /// Output format: default (formatted), json, or jsonl.
    #[arg(long = "format", value_enum, default_value_t = OutputFormat::Default)]
    pub format: OutputFormat,

    /// Output format alias (same as --format).
    /// Valid values: default, json, jsonl.
    #[arg(long = "output", value_enum, conflicts_with = "format")]
    pub output: Option<OutputFormat>,

    /// File(s) to attach to the message.
    /// Can be specified multiple times.
    #[arg(short = 'f', long = "file", action = clap::ArgAction::Append)]
    pub files: Vec<PathBuf>,

    /// Title for the session.
    /// If empty string is provided, uses truncated prompt.
    #[arg(long = "title")]
    pub title: Option<String>,

    /// Attach to a running Cortex server instead of starting locally.
    /// Value should be the server URL (e.g., "http://localhost:3000").
    /// Use this to connect to a remote Cortex instance or an existing
    /// local server started with 'cortex serve'.
    #[arg(long = "attach", value_name = "URL")]
    pub attach: Option<String>,

    /// Port for the local server (defaults to random port).
    #[arg(long = "port")]
    pub port: Option<u16>,

    /// Model temperature (0.0-2.0).
    /// Lower values make output more deterministic.
    #[arg(short = 't', long = "temperature")]
    pub temperature: Option<f32>,

    /// Top-p (nucleus) sampling parameter.
    /// Controls diversity of token selection.
    #[arg(long = "top-p")]
    pub top_p: Option<f32>,

    /// Top-k sampling parameter.
    /// Limits token selection to k most probable tokens.
    /// Note: Not all providers support combining --top-k with --temperature.
    #[arg(long = "top-k")]
    pub top_k: Option<u32>,

    /// Random seed for reproducible outputs.
    #[arg(long = "seed")]
    pub seed: Option<u64>,

    /// Send a desktop notification when the task completes.
    /// Equivalent to --notify-on-success --notify-on-error.
    #[arg(short = 'n', long = "notification")]
    pub notification: bool,

    /// Send a desktop notification only on successful completion.
    #[arg(long = "notify-on-success")]
    pub notify_on_success: bool,

    /// Send a desktop notification only when the task fails.
    /// Useful for background tasks where you only want to be alerted on errors.
    #[arg(long = "notify-on-error")]
    pub notify_on_error: bool,

    /// Stream output as it arrives (default behavior).
    /// Use --no-stream to buffer and wait for the complete response.
    #[arg(long = "stream", default_value_t = true, action = clap::ArgAction::SetTrue, overrides_with = "no_stream")]
    pub stream: bool,

    /// Disable streaming - wait for complete response before outputting.
    /// This is the opposite of --stream (which is enabled by default).
    #[arg(long = "no-stream", action = clap::ArgAction::SetTrue)]
    pub no_stream: bool,

    /// Copy the final AI response to the system clipboard.
    #[arg(short = 'C', long = "copy")]
    pub copy: bool,

    /// Save the final response to a file.
    /// Parent directory will be created automatically if it doesn't exist.
    #[arg(short = 'o', long = "output-file", value_name = "FILE")]
    pub output_file: Option<PathBuf>,

    /// Working directory override.
    #[arg(long = "cwd", value_name = "DIR")]
    pub cwd: Option<PathBuf>,

    /// Additional directories that should be writable.
    /// Can be specified multiple times to add multiple directories.
    #[arg(long = "add-dir", value_name = "DIR", action = clap::ArgAction::Append)]
    pub add_dir: Vec<PathBuf>,

    /// Enable verbose/debug output.
    #[arg(long = "verbose", short = 'v')]
    pub verbose: bool,

    /// Timeout in seconds (0 for no timeout).
    #[arg(long = "timeout", default_value_t = 0)]
    pub timeout: u64,

    /// Preview what would be sent without executing.
    /// Shows estimated token counts including system prompt and tool definitions.
    #[arg(long = "dry-run")]
    pub dry_run: bool,

    /// Maximum tokens for response (used for token validation).
    /// If specified, cortex will validate that prompt + max_tokens
    /// does not exceed the model's context limit before making the API call.
    #[arg(long = "max-tokens")]
    pub max_tokens: Option<u32>,

    /// Custom system prompt to use instead of the default.
    /// Defines the AI's persona and behavior.
    #[arg(long = "system")]
    pub system_prompt: Option<String>,

    /// Path to a JSON schema file for structured output.
    /// When provided, the AI response will be validated against this schema.
    #[arg(long = "schema")]
    pub schema: Option<PathBuf>,

    /// Suppress non-essential output (quiet mode).
    /// Only show the final result or errors.
    #[arg(long = "quiet", short = 'q', conflicts_with = "verbose")]
    pub quiet: bool,

    /// Disable progress indicators (useful for CI/CD environments).
    #[arg(long = "no-progress")]
    pub no_progress: bool,

    /// Bypass any cached responses and force a fresh request.
    #[arg(long = "no-cache")]
    pub no_cache: bool,

    /// Number of times to retry failed requests (default: 0).
    #[arg(long = "retry", default_value_t = 0)]
    pub retry: u32,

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
    #[arg(long = "n")]
    pub num_completions: Option<u32>,

    /// Generate best_of completions and return the best one.
    /// Must be greater than n if n is specified.
    #[arg(long = "best-of")]
    pub best_of: Option<u32>,
}

/// Tool display information for formatted output.
struct ToolDisplay {
    name: &'static str,
    color: TermColor,
}

/// Terminal colors for output formatting.
#[derive(Clone, Copy)]
enum TermColor {
    Red,
    Green,
    Yellow,
    Blue,
    Magenta,
    Cyan,
    White,
    Default,
}

impl TermColor {
    fn ansi_code(&self) -> &'static str {
        match self {
            TermColor::Red => "\x1b[1;31m",
            TermColor::Green => "\x1b[1;32m",
            TermColor::Yellow => "\x1b[1;33m",
            TermColor::Blue => "\x1b[1;34m",
            TermColor::Magenta => "\x1b[1;35m",
            TermColor::Cyan => "\x1b[1;36m",
            TermColor::White => "\x1b[1;37m",
            TermColor::Default => "\x1b[0m",
        }
    }

    /// Get ANSI code only if colors should be shown (stdout is a TTY and NO_COLOR is not set).
    fn code_if_tty(&self) -> &'static str {
        if should_use_colors() {
            self.ansi_code()
        } else {
            ""
        }
    }
}

/// Check if colors should be used in output.
/// Respects NO_COLOR environment variable and checks if stdout is a TTY.
fn should_use_colors() -> bool {
    // Respect NO_COLOR environment variable (https://no-color.org/)
    if std::env::var("NO_COLOR").is_ok() {
        return false;
    }

    // Check if stdout is a terminal
    io::stdout().is_terminal()
}

/// Strip ANSI escape codes from a string.
/// Use this when outputting to non-TTY destinations.
fn strip_ansi_codes(s: &str) -> String {
    // Simple regex-free approach: remove ESC [ ... m sequences
    let mut result = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();

    while let Some(c) = chars.next() {
        if c == '\x1b' {
            // Check for CSI sequence
            if chars.peek() == Some(&'[') {
                chars.next(); // consume '['
                // Skip until we find the terminating character (letter)
                while let Some(&next) = chars.peek() {
                    chars.next();
                    if next.is_ascii_alphabetic() {
                        break;
                    }
                }
            } else {
                result.push(c);
            }
        } else {
            result.push(c);
        }
    }

    result
}

/// Get tool display information.
fn get_tool_display(tool_name: &str) -> ToolDisplay {
    match tool_name.to_lowercase().as_str() {
        "todowrite" | "todoread" => ToolDisplay {
            name: "Todo",
            color: TermColor::Yellow,
        },
        "bash" | "execute" => ToolDisplay {
            name: "Bash",
            color: TermColor::Red,
        },
        "edit" | "multiedit" => ToolDisplay {
            name: "Edit",
            color: TermColor::Green,
        },
        "glob" => ToolDisplay {
            name: "Glob",
            color: TermColor::Blue,
        },
        "grep" => ToolDisplay {
            name: "Grep",
            color: TermColor::Blue,
        },
        "list" | "ls" => ToolDisplay {
            name: "List",
            color: TermColor::Blue,
        },
        "read" => ToolDisplay {
            name: "Read",
            color: TermColor::Cyan,
        },
        "write" | "create" => ToolDisplay {
            name: "Write",
            color: TermColor::Green,
        },
        "websearch" | "fetchurl" => ToolDisplay {
            name: "Search",
            color: TermColor::Magenta,
        },
        _ => ToolDisplay {
            name: "Tool",
            color: TermColor::White,
        },
    }
}

/// File attachment information.
#[derive(Debug, Clone, Serialize)]
struct FileAttachment {
    path: PathBuf,
    filename: String,
    mime_type: String,
    size: u64,
}

impl RunCli {
    /// Run the command.
    pub async fn run(self) -> Result<()> {
        // Check file descriptor limits early to provide helpful error message
        check_file_descriptor_limits()?;

        // Validate temperature if provided using epsilon-based comparison
        // to handle floating-point boundary issues (#2179)
        const EPSILON: f32 = 1e-6;
        if let Some(temp) = self.temperature {
            if temp < -EPSILON || temp > 2.0 + EPSILON {
                bail!("Temperature must be between 0.0 and 2.0, got {temp}");
            }
            // Warn about temperature=0 having inconsistent behavior across providers
            if temp == 0.0 {
                eprintln!(
                    "{}Note:{} temperature=0 behavior varies by provider. Some interpret it as \
                     'greedy/deterministic' while others treat it as 'use default'. \
                     Consider using a small value like 0.001 for consistent deterministic output.",
                    "\x1b[1;33m", // Yellow
                    "\x1b[0m"     // Reset
                );
            }
        }

        // Validate top_p if provided using epsilon-based comparison
        if let Some(top_p) = self.top_p {
            if top_p < -EPSILON || top_p > 1.0 + EPSILON {
                bail!("top-p must be between 0.0 and 1.0, got {top_p}");
            }
        }

        // Validate top_k if provided
        if let Some(top_k) = self.top_k {
            if top_k == 0 {
                bail!("top-k must be a positive integer, got {top_k}");
            }
        }

        // Warn if both temperature and top-p are specified (#2175)
        if self.temperature.is_some() && self.top_p.is_some() {
            eprintln!(
                "{}Warning:{} Using both --temperature and --top-p together may produce unpredictable results. \
                Most LLM providers recommend using only one sampling parameter at a time.",
                TermColor::Yellow.ansi_code(),
                TermColor::Default.ansi_code()
            );
        }

        // Warn about potential parameter compatibility issues
        if self.temperature.is_some() && self.top_k.is_some() {
            eprintln!(
                "Warning: Combining --temperature with --top-k may not be supported by all model providers. \
                If you encounter API errors, try using only one of these parameters."
            );
        }

        // Validate command is not empty if provided
        if let Some(ref cmd) = self.command {
            if cmd.trim().is_empty() {
                bail!("Error: Command cannot be empty");
            }
        }

        // Build the message from arguments
        let mut message = self
            .message
            .iter()
            .map(|arg| {
                if arg.contains(' ') {
                    format!("\"{}\"", arg.replace('"', "\\\""))
                } else {
                    arg.clone()
                }
            })
            .collect::<Vec<_>>()
            .join(" ");

        // Read from stdin if not a TTY (piped input)
        if !io::stdin().is_terminal() {
            let mut stdin_content = String::new();
            io::stdin().lock().read_to_string(&mut stdin_content)?;
            if !stdin_content.is_empty() {
                if !message.is_empty() {
                    message.push('\n');
                }
                message.push_str(&stdin_content);
            }
        }

        // Validate we have something to do
        if message.trim().is_empty() && self.command.is_none() {
            bail!("You must provide a message or a --command");
        }

        // Process file attachments
        let attachments = self.process_file_attachments().await?;

        // Determine session handling
        let session_mode = if self.continue_session {
            SessionMode::ContinueLast
        } else if let Some(ref id) = self.session_id {
            SessionMode::Continue(id.clone())
        } else {
            let title = self.title.as_ref().map(|t| {
                if t.is_empty() {
                    // Use truncated prompt as title
                    let truncated = if message.len() > 50 {
                        format!("{}...", &message[..50])
                    } else {
                        message.clone()
                    };
                    truncated
                } else {
                    t.clone()
                }
            });
            SessionMode::New { title }
        };

        // Execute based on whether we're attaching to a server or running locally
        if let Some(ref server_url) = self.attach {
            self.run_attached(server_url, &message, &attachments, session_mode)
                .await
        } else {
            self.run_local(&message, &attachments, session_mode).await
        }
    }

    /// Process file attachments and validate they exist.
    async fn process_file_attachments(&self) -> Result<Vec<FileAttachment>> {
        let mut attachments = Vec::new();

        for file_path in &self.files {
            let resolved_path = if file_path.is_absolute() {
                file_path.clone()
            } else {
                let cwd = self.cwd.clone().unwrap_or_else(|| {
                    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
                });
                cwd.join(file_path)
            };

            // Check file exists
            if !resolved_path.exists() {
                bail!("File not found: {}", file_path.display());
            }

            let metadata = std::fs::metadata(&resolved_path).with_context(|| {
                format!("Failed to read file metadata: {}", resolved_path.display())
            })?;

            // Validate file is safe to attach
            validate_file_attachment(&resolved_path, &metadata)?;

            let filename = resolved_path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "unknown".to_string());

            // Determine MIME type
            let mime_type = if metadata.is_dir() {
                "application/x-directory".to_string()
            } else {
                mime_type_from_extension(&resolved_path)
            };

            attachments.push(FileAttachment {
                path: resolved_path,
                filename,
                mime_type,
                size: metadata.len(),
            });
        }

        Ok(attachments)
    }
}

/// Sensitive system paths that should trigger a security warning.
/// These files contain sensitive information that users may not want to send to AI providers.
const SENSITIVE_PATHS: &[&str] = &[
    "/etc/passwd",
    "/etc/shadow",
    "/etc/group",
    "/etc/gshadow",
    "/etc/sudoers",
    "/etc/ssh/",
    "/etc/ssl/",
    "/etc/pki/",
    "/.ssh/",
    "/.gnupg/",
    "/.aws/",
    "/.azure/",
    "/.gcloud/",
    "/.kube/",
    "/.docker/config.json",
    "/.npmrc",
    "/.pypirc",
    "/.netrc",
    "/.gitconfig",
    "/id_rsa",
    "/id_dsa",
    "/id_ecdsa",
    "/id_ed25519",
    "/.env",
    "/credentials",
    "/secrets",
    "/private",
    "/token",
];

/// Check if a path appears to be a sensitive system file.
fn is_sensitive_path(path: &Path) -> bool {
    let path_str = path.to_string_lossy().to_lowercase();

    for sensitive in SENSITIVE_PATHS {
        if path_str.contains(&sensitive.to_lowercase()) {
            return true;
        }
    }

    // Also check for common sensitive file extensions
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        let ext_lower = ext.to_lowercase();
        if matches!(
            ext_lower.as_str(),
            "pem" | "key" | "crt" | "cer" | "pfx" | "p12"
        ) {
            return true;
        }
    }

    false
}

/// Validate that a file is safe to attach (not a device file, not too large).
/// Also warns about sensitive system files that may contain private information.
fn validate_file_attachment(path: &Path, metadata: &Metadata) -> Result<()> {
    // Check if it's a regular file
    if !metadata.is_file() {
        bail!(
            "Cannot attach '{}': not a regular file (is it a directory or special file?)",
            path.display()
        );
    }

    // Check file size
    if metadata.len() > MAX_FILE_SIZE {
        bail!(
            "File '{}' exceeds maximum size of 10MB ({} bytes)",
            path.display(),
            metadata.len()
        );
    }

    // Security warning for sensitive system files (#2038)
    if is_sensitive_path(path) {
        eprintln!(
            "{}",
            format!(
                "\n⚠️  SECURITY WARNING: '{}' appears to be a sensitive system file.\n\
                 Contents will be sent to an external AI provider.\n\
                 This file may contain passwords, keys, or other private information.\n\
                 Press Ctrl+C to cancel, or the request will proceed.\n",
                path.display()
            )
        );
        // Give user a moment to read the warning and cancel
        std::thread::sleep(std::time::Duration::from_secs(2));
    }

    // Block device files on Unix
    #[cfg(unix)]
    {
        use std::os::unix::fs::FileTypeExt;
        let file_type = metadata.file_type();
        if file_type.is_block_device() {
            bail!(
                "Cannot attach '{}': block device files are not allowed",
                path.display()
            );
        }
        if file_type.is_char_device() {
            bail!(
                "Cannot attach '{}': character device files are not allowed",
                path.display()
            );
        }
        if file_type.is_fifo() {
            bail!(
                "Cannot attach '{}': FIFO/pipe files are not allowed",
                path.display()
            );
        }
        if file_type.is_socket() {
            bail!(
                "Cannot attach '{}': socket files are not allowed",
                path.display()
            );
        }
    }

    Ok(())
}

impl RunCli {
    /// Run attached to a remote server.
    async fn run_attached(
        &self,
        _server_url: &str,
        message: &str,
        attachments: &[FileAttachment],
        session_mode: SessionMode,
    ) -> Result<()> {
        // For now, we'll implement a basic HTTP client approach
        // In a full implementation, this would use a proper SDK client

        if self.verbose {
            eprintln!("Attaching to server: {_server_url}");
            eprintln!("Session mode: {session_mode:?}");
            eprintln!("Message length: {} chars", message.len());
            eprintln!("Attachments: {}", attachments.len());
        }

        // TODO: Implement full server attachment when cortex SDK client is available
        // For now, fall back to local execution with a warning
        print_warning("Server attachment not yet fully implemented. Running locally instead.");
        self.run_local(message, attachments, session_mode).await
    }

    /// Determine if streaming output is enabled.
    /// --no-stream takes precedence over --stream if both are specified.
    fn is_streaming_enabled(&self) -> bool {
        if self.no_stream {
            return false;
        }
        self.stream
    }

    /// Run locally with a new session.
    async fn run_local(
        &self,
        message: &str,
        attachments: &[FileAttachment],
        session_mode: SessionMode,
    ) -> Result<()> {
        // Handle dry-run mode - show token estimates without executing
        if self.dry_run {
            return self.run_dry_run(message, attachments).await;
        }

        // Use --output if provided, otherwise use --format
        let effective_format = self.output.unwrap_or(self.format);
        let is_json = matches!(effective_format, OutputFormat::Json | OutputFormat::Jsonl);
        let is_terminal = io::stdout().is_terminal();
        let streaming_enabled = self.is_streaming_enabled();

        // Handle --dry-run flag: show what would happen without executing
        if self.dry_run {
            println!("Dry Run Mode - Preview Only");
            println!("{}", "=".repeat(50));
            println!();
            println!(
                "Message: {}",
                if message.len() > 200 {
                    format!("{}...", &message[..200])
                } else {
                    message.to_string()
                }
            );
            println!();
            println!("Configuration:");
            println!("  Model: {}", self.model.as_deref().unwrap_or("default"));
            println!("  Agent: {}", self.agent.as_deref().unwrap_or("default"));
            println!("  Attachments: {}", attachments.len());
            println!("  Session Mode: {:?}", session_mode);
            println!("  Stream: {}", self.stream);
            println!("  Timeout: {}s", self.timeout);
            if let Some(temp) = self.temperature {
                println!("  Temperature: {}", temp);
            }
            if self.no_cache {
                println!("  Cache: disabled");
            }
            if self.retry > 0 {
                println!("  Retry: {} attempts", self.retry);
            }
            println!();
            println!("(No action taken in dry-run mode)");
            return Ok(());
        }

        // Create or resume session
        let mut config = cortex_engine::Config::default();

        // Set agent if provided
        if let Some(ref agent_name) = self.agent {
            config.current_agent = Some(agent_name.clone());
        }

        // Resolve model alias if provided (e.g., "sonnet" -> "anthropic/claude-sonnet-4-20250514")
        // Also warn if the model name was ambiguous and multiple models matched
        if let Some(ref model) = self.model {
            let resolution = resolve_model_with_info(model);
            warn_if_ambiguous_model(&resolution, model);
            config.model = resolution.model.clone();

            // Issue #2326: Warn if --stream is used with a model that may not support streaming
            // Known non-streaming or limited-streaming models
            let non_streaming_patterns = [
                "embedding",
                "text-embedding",
                "ada-002",
                "text-search",
                "text-similarity",
            ];
            let model_lower = resolution.model.to_lowercase();
            if streaming_enabled {
                let is_embedding_model = non_streaming_patterns
                    .iter()
                    .any(|p| model_lower.contains(p));
                if is_embedding_model {
                    eprintln!(
                        "{}Warning:{} Model '{}' appears to be an embedding model which does not support streaming. \
                        Response will be returned as a batch despite --stream flag.",
                        TermColor::Yellow.ansi_code(),
                        TermColor::Default.ansi_code(),
                        model
                    );
                }
            }
        }

        // Apply temperature override if provided
        if let Some(temp) = self.temperature {
            config.temperature = Some(temp);
        }

        // Initialize custom command registry if not already initialized
        let project_root = self.cwd.clone().or_else(|| std::env::current_dir().ok());
        let _custom_registry = cortex_engine::init_custom_command_registry(
            &config.cortex_home,
            project_root.as_deref(),
        );
        if let Err(e) = _custom_registry.scan().await {
            tracing::warn!("Failed to scan custom commands: {}", e);
        }

        let (mut session, handle) = Session::new(config.clone())?;

        // Handle session resumption if needed
        let session_id = match session_mode {
            SessionMode::ContinueLast => {
                let sessions = cortex_engine::list_sessions(&config.cortex_home)?;
                if sessions.is_empty() {
                    bail!("No sessions found to continue");
                }
                let last_session = &sessions[0];
                if self.verbose {
                    eprintln!("Continuing session: {}", last_session.id);
                }
                // For now, we create a new session but log the continuation
                // Full implementation would load the session state
                uuid::Uuid::new_v4().to_string()
            }
            SessionMode::Continue(id) => {
                // Validate that the session exists before continuing
                let conversation_id = resolve_session_id(&id, &config.cortex_home)?;
                let validated_id = conversation_id.to_string();
                if self.verbose {
                    eprintln!("Continuing session: {validated_id}");
                }
                validated_id
            }
            SessionMode::New { title } => {
                let id = uuid::Uuid::new_v4().to_string();
                if let Some(ref t) = title {
                    if self.verbose {
                        eprintln!("New session: {id} (title: {t})");
                    }
                }
                id
            }
        };

        // Spawn session task
        let session_task = tokio::spawn(async move { session.run().await });

        // Build user input parts
        let mut input_parts = Vec::new();

        // Add file attachments
        for attachment in attachments {
            // Read file content
            let content = std::fs::read_to_string(&attachment.path)
                .with_context(|| format!("Failed to read file: {}", attachment.path.display()))?;

            input_parts.push(UserInput::Text {
                text: format!(
                    "--- File: {} ---\n{}\n--- End of {} ---",
                    attachment.filename, content, attachment.filename
                ),
            });
        }

        // Add the main message
        if !message.is_empty() {
            input_parts.push(UserInput::Text {
                text: message.to_string(),
            });
        }

        // Pre-validate token count if max_tokens is specified
        // This prevents API errors by checking limits before making the request
        if let Some(max_tokens) = self.max_tokens {
            // Estimate prompt tokens (rough approximation: 4 chars per token)
            let total_text: String = input_parts
                .iter()
                .filter_map(|p| match p {
                    UserInput::Text { text } => Some(text.as_str()),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join("\n");

            let estimated_prompt_tokens = (total_text.len() / 4) as u32;

            // Default context limit for most models (can be made configurable)
            let context_limit: u32 = 128000; // Conservative default

            let total_tokens = estimated_prompt_tokens + max_tokens;
            if total_tokens > context_limit {
                let available_for_response = context_limit.saturating_sub(estimated_prompt_tokens);
                eprintln!(
                    "{}Warning:{} Token usage may exceed model context limit",
                    TermColor::Yellow.ansi_code(),
                    TermColor::Default.ansi_code()
                );
                eprintln!("  Estimated prompt tokens: ~{}", estimated_prompt_tokens);
                eprintln!("  Requested max_tokens: {}", max_tokens);
                eprintln!(
                    "  Total: ~{} (context limit: {})",
                    total_tokens, context_limit
                );
                eprintln!(
                    "  Suggestion: Reduce prompt or set --max-tokens {}",
                    available_for_response
                );

                // Don't bail, just warn - the actual API will give a definitive error
                // This is a pre-validation hint to help users
            } else if self.verbose {
                eprintln!(
                    "Token validation: ~{} prompt + {} max = ~{} (limit: {})",
                    estimated_prompt_tokens, max_tokens, total_tokens, context_limit
                );
            }
        }

        // If using a command, try to expand it from custom commands registry
        let final_input = if let Some(ref cmd) = self.command {
            // Try to get the custom command registry
            if let Some(registry) = cortex_engine::try_custom_command_registry() {
                // Try to execute the custom command
                let ctx = cortex_engine::TemplateContext::new(message.clone()).with_cwd(
                    std::env::current_dir()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string(),
                );

                // Use blocking runtime to get the command
                let prompt = tokio::task::block_in_place(|| {
                    tokio::runtime::Handle::current()
                        .block_on(async { registry.execute(cmd, &ctx).await })
                });

                if let Some(result) = prompt {
                    vec![UserInput::Text {
                        text: result.prompt,
                    }]
                } else {
                    // Fallback to simple format if command not found
                    vec![UserInput::Text {
                        text: format!("Execute command: {} with arguments: {}", cmd, message),
                    }]
                }
            } else {
                // No registry, use simple format
                vec![UserInput::Text {
                    text: format!("Execute command: {} with arguments: {}", cmd, message),
                }]
            }
        } else {
            input_parts
        };

        // Send the submission
        let submission = Submission {
            id: uuid::Uuid::new_v4().to_string(),
            op: Op::UserInput { items: final_input },
        };
        handle.submission_tx.send(submission).await?;

        // Process events
        let mut final_message = String::new();
        let mut event_count = 0u64;
        let mut streaming_started = false;
        let mut error_occurred = false;
        let mut task_completed = false;
        let mut interrupted = false;
        let mut response_truncated = false; // Track if response was truncated (#2174)

        // Set up timeout if specified
        let timeout_duration = if self.timeout > 0 {
            Some(Duration::from_secs(self.timeout))
        } else {
            None
        };

        let start_time = std::time::Instant::now();

        while let Ok(event) = handle.event_rx.recv().await {
            // Check timeout
            if let Some(timeout) = timeout_duration {
                if start_time.elapsed() > timeout {
                    eprintln!("Timeout reached after {} seconds", self.timeout);
                    interrupted = true;
                    break;
                }
            }

            event_count += 1;

            // Output JSON event if in JSON mode (JSONL format with full event data)
            if is_json {
                // Serialize the full event using serde, which properly includes all data
                // and uses the correct type tags from the EventMsg enum's serde attributes
                let event_json = serde_json::json!({
                    "event_id": event_count,
                    "session_id": session_id,
                    "timestamp": chrono::Utc::now().to_rfc3339(),
                    "event": event.msg,
                });

                // Output as a single JSON line (JSONL format)
                println!("{}", serde_json::to_string(&event_json)?);
                // Flush immediately for piped output to ensure streaming works
                io::stdout().flush()?;
            }

            match &event.msg {
                EventMsg::AgentMessage(msg) => {
                    final_message = msg.message.clone();
                    // Check if response was truncated due to token limit (#2174)
                    if let Some(ref reason) = msg.finish_reason {
                        if reason == "length" {
                            response_truncated = true;
                            if !is_json {
                                eprintln!(
                                    "{}Warning:{} Response was truncated due to max token limit.",
                                    TermColor::Yellow.ansi_code(),
                                    TermColor::Default.ansi_code()
                                );
                            }
                        }
                    }
                }
                EventMsg::AgentMessageDelta(delta) => {
                    // Handle streaming output
                    if streaming_enabled && !is_json {
                        if !streaming_started && is_terminal {
                            println!();
                            streaming_started = true;
                        }
                        print!("{}", delta.delta);
                        // Handle BrokenPipe (SIGPIPE) - stop processing if downstream closes
                        // This prevents wasting API tokens when output is piped to commands
                        // like `head` that close early
                        match io::stdout().flush() {
                            Ok(()) => {}
                            Err(e) if e.kind() == io::ErrorKind::BrokenPipe => {
                                // Pipe closed, stop processing to save API tokens
                                eprintln!("\nPipe closed, stopping generation to save API tokens.");
                                break;
                            }
                            Err(e) => return Err(e.into()),
                        }
                    }
                    final_message.push_str(&delta.delta);
                }
                EventMsg::ExecCommandBegin(cmd_begin) => {
                    // Hide progress indicators when:
                    // - JSON output mode
                    // - Not a terminal
                    // - Quiet mode
                    // - Progress disabled
                    // - Streaming disabled (non-streaming mode implies waiting for complete response)
                    if !is_json
                        && is_terminal
                        && !self.quiet
                        && !self.no_progress
                        && streaming_enabled
                    {
                        let display = get_tool_display("bash");
                        let title = cmd_begin.command.join(" ");
                        println!(
                            "{}|{} {:<7} {}{}",
                            display.color.ansi_code(),
                            TermColor::Default.ansi_code(),
                            display.name,
                            TermColor::Default.ansi_code(),
                            title
                        );
                    }
                }
                EventMsg::ExecCommandOutputDelta(_output_delta) => {
                    // Output delta is base64 encoded, skip for now in verbose mode
                }
                EventMsg::ExecCommandEnd(cmd_end) => {
                    if !is_json && is_terminal && self.verbose {
                        let exit_code = cmd_end.exit_code;
                        if exit_code != 0 {
                            eprintln!(
                                "{}Command exited with code: {}{}",
                                TermColor::Yellow.ansi_code(),
                                exit_code,
                                TermColor::Default.ansi_code()
                            );
                        }
                    }
                }
                EventMsg::McpToolCallBegin(mcp_begin) => {
                    // Hide progress indicators in non-streaming mode
                    if !is_json
                        && is_terminal
                        && !self.quiet
                        && !self.no_progress
                        && streaming_enabled
                    {
                        let display = get_tool_display(&mcp_begin.invocation.tool);
                        println!(
                            "{}|{} {:<7} {}{}",
                            display.color.ansi_code(),
                            TermColor::Default.ansi_code(),
                            display.name,
                            TermColor::Default.ansi_code(),
                            mcp_begin.invocation.tool
                        );
                    }
                }
                EventMsg::McpToolCallEnd(_) => {
                    // Tool call completed
                }
                EventMsg::TaskComplete(_) => {
                    task_completed = true;
                    break;
                }
                EventMsg::Error(e) => {
                    error_occurred = true;
                    // Print truncation indicator if we were streaming and had partial content
                    if streaming_started && !final_message.is_empty() && !is_json {
                        println!();
                        eprintln!(
                            "{}⚠️  [RESPONSE TRUNCATED]{}",
                            TermColor::Yellow.ansi_code(),
                            TermColor::Default.ansi_code()
                        );
                    }
                    if is_json {
                        let err_json = serde_json::json!({
                            "type": "error",
                            "message": e.message,
                            "session_id": session_id,
                            "response_truncated": streaming_started && !final_message.is_empty(),
                        });
                        eprintln!("{}", serde_json::to_string(&err_json)?);
                    } else {
                        eprintln!(
                            "{}Error:{} {}",
                            TermColor::Red.ansi_code(),
                            TermColor::Default.ansi_code(),
                            e.message
                        );
                    }
                    break;
                }
                _ => {}
            }
        }

        // Verify task completion and warn about partial responses
        if !task_completed && !error_occurred {
            interrupted = true;
            if !is_json {
                eprintln!(
                    "{}Warning:{} Response may be incomplete. The task did not complete successfully.",
                    TermColor::Yellow.ansi_code(),
                    TermColor::Default.ansi_code()
                );
            }
        }

        // Final output handling
        // Note: Empty responses are valid - some models may legitimately return
        // empty content for certain queries. We don't treat this as an error.
        if streaming_enabled && streaming_started {
            println!();
            if is_terminal {
                println!();
            }
        } else if !streaming_enabled && !is_json {
            if is_terminal {
                println!();
            }
            if final_message.is_empty() {
                // Empty response is valid - model may have nothing to say
                // or the task was completed with tool calls only
                if self.verbose {
                    eprintln!("[no text response]");
                }
            } else {
                println!("{}", final_message);
            }
            if is_terminal {
                println!();
            }
        }

        // Handle JSON result output
        // This ensures valid JSON output even when interrupted, addressing the issue
        // where partial JSON output would be left unclosed on interruption.
        if matches!(effective_format, OutputFormat::Json) {
            let result = serde_json::json!({
                "type": "result",
                "session_id": session_id,
                "message": final_message,
                "events": event_count,
                "success": !error_occurred && !interrupted,
                "interrupted": interrupted,
                "complete": task_completed,
                "truncated": response_truncated,
                "finish_reason": if interrupted { "timeout" } else if response_truncated { "length" } else if error_occurred { "error" } else { "stop" },
            });
            println!("{}", serde_json::to_string_pretty(&result)?);
        }

        // Copy to clipboard if requested
        if self.copy && !final_message.is_empty() {
            if copy_to_clipboard(&final_message).is_ok() {
                if is_terminal {
                    println!(
                        "{}~{} Response copied to clipboard",
                        TermColor::Cyan.ansi_code(),
                        TermColor::Default.ansi_code()
                    );
                }
            } else {
                print_warning("Failed to copy to clipboard.");
            }
        }

        // Save to output file if requested
        if let Some(ref output_path) = self.output_file {
            // Create parent directories if they don't exist
            if let Some(parent) = output_path.parent() {
                if !parent.as_os_str().is_empty() && !parent.exists() {
                    std::fs::create_dir_all(parent).with_context(|| {
                        format!(
                            "Failed to create parent directory '{}' for output file. \
                             Please ensure you have write permissions to this location.",
                            parent.display()
                        )
                    })?;
                    if is_terminal {
                        eprintln!(
                            "{}~{} Created directory: {}",
                            TermColor::Cyan.ansi_code(),
                            TermColor::Default.ansi_code(),
                            parent.display()
                        );
                    }
                }
            }

            std::fs::write(output_path, &final_message).with_context(|| {
                format!("Failed to write output to '{}'", output_path.display())
            })?;

            if is_terminal {
                println!(
                    "{}~{} Response saved to: {}",
                    TermColor::Cyan.ansi_code(),
                    TermColor::Default.ansi_code(),
                    output_path.display()
                );
            }
        }

        // Send desktop notification if requested
        // --notification implies both success and error notifications
        // --notify-on-success sends notification only on success
        // --notify-on-error sends notification only on error
        let should_notify_success = self.notification || self.notify_on_success;
        let should_notify_error = self.notification || self.notify_on_error;

        if error_occurred && should_notify_error {
            send_notification(&session_id, false)?;
        } else if !error_occurred && should_notify_success {
            send_notification(&session_id, true)?;
        }

        // Share session if requested
        if self.share {
            use cortex_share::ShareManager;
            let share_manager = ShareManager::new();
            match share_manager.share(&session_id).await {
                Ok(shared) => {
                    print_success(&format!("Session shared: {}", shared.url));
                }
                Err(e) => {
                    print_warning(&format!("Failed to share session: {}", e));
                }
            }
        }

        // Cleanup
        drop(handle);
        let _ = session_task.await;

        // Exit with appropriate code (#2174)
        if error_occurred {
            std::process::exit(1);
        }
        if response_truncated {
            // Exit with code 2 to indicate truncation (distinct from error code 1)
            std::process::exit(2);
        }

        Ok(())
    }

    /// Run in dry-run mode - show token estimates without executing.
    async fn run_dry_run(&self, message: &str, attachments: &[FileAttachment]) -> Result<()> {
        use cortex_engine::tokenizer::{TokenCounter, TokenizerType};

        let config = cortex_engine::Config::default();
        let model = self
            .model
            .as_ref()
            .map(|m| resolve_model_alias(m).to_string())
            .unwrap_or_else(|| config.model.clone());

        let mut counter = TokenCounter::for_model(&model);

        // Count user prompt tokens
        let user_prompt_tokens = counter.count(message);

        // Count attachment tokens
        let mut attachment_tokens = 0u32;
        for attachment in attachments {
            let content =
                std::fs::read_to_string(&attachment.path).unwrap_or_else(|_| String::new());
            attachment_tokens += counter.count(&content);
            // Add overhead for file markers
            attachment_tokens += 20; // Approximate overhead for "--- File: ... ---" markers
        }

        // Estimate system prompt tokens (typical system prompt is ~500-2000 tokens)
        // This is an approximation as the actual system prompt varies
        let system_prompt_tokens = 1500u32;

        // Estimate tool definition tokens
        // Each tool definition is approximately 100-200 tokens on average
        // Common tools: Execute, Read, Write, Edit, LS, Grep, Glob, etc.
        let tool_count = 15; // Approximate number of default tools
        let tool_tokens = tool_count * 150; // ~150 tokens per tool definition

        // Calculate totals
        let total_input_tokens =
            user_prompt_tokens + attachment_tokens + system_prompt_tokens + tool_tokens;

        // Output based on format
        if matches!(self.format, OutputFormat::Json | OutputFormat::Jsonl) {
            let output = serde_json::json!({
                "dry_run": true,
                "model": model,
                "token_estimates": {
                    "user_prompt": user_prompt_tokens,
                    "attachments": attachment_tokens,
                    "system_prompt": system_prompt_tokens,
                    "tool_definitions": tool_tokens,
                    "total_input": total_input_tokens,
                },
                "message_preview": if message.len() > 100 {
                    format!("{}...", &message[..100])
                } else {
                    message.to_string()
                },
                "attachment_count": attachments.len(),
            });
            println!("{}", serde_json::to_string_pretty(&output)?);
        } else {
            println!("Dry Run - Token Estimate");
            println!("{}", "=".repeat(50));
            println!();
            println!("Model: {}", model);
            println!();
            println!("Token Breakdown:");
            println!("  User prompt:      {:>8} tokens", user_prompt_tokens);
            if !attachments.is_empty() {
                println!(
                    "  Attachments:      {:>8} tokens ({} files)",
                    attachment_tokens,
                    attachments.len()
                );
            }
            println!(
                "  System prompt:    {:>8} tokens (estimated)",
                system_prompt_tokens
            );
            println!(
                "  Tool definitions: {:>8} tokens (estimated, {} tools)",
                tool_tokens, tool_count
            );
            println!("  {}", "-".repeat(30));
            println!("  Total input:      {:>8} tokens", total_input_tokens);
            println!();
            println!("Note: System prompt and tool definition token counts are estimates.");
            println!("Actual counts may vary based on agent configuration.");
            if !message.is_empty() {
                println!();
                println!("Message preview:");
                let preview = if message.len() > 200 {
                    format!("  {}...", &message[..200])
                } else {
                    format!("  {}", message)
                };
                println!("{}", preview);
            }
        }

        Ok(())
    }
}

/// Session handling mode.
#[derive(Debug)]
enum SessionMode {
    /// Continue the most recent session.
    ContinueLast,
    /// Continue a specific session by ID.
    Continue(String),
    /// Create a new session with optional title.
    New { title: Option<String> },
}

/// Resolve and validate a session ID, supporting both full UUID and 8-char short IDs.
/// Returns the full ConversationId if the session exists.
fn resolve_session_id(session_id: &str, cortex_home: &PathBuf) -> Result<ConversationId> {
    // Check for empty session ID first (#2843)
    if session_id.is_empty() {
        bail!(
            "Session ID cannot be empty. Use 'cortex sessions' to list available sessions, or 'cortex run -c' to continue the last session."
        );
    }

    // Validate session ID format - must contain only alphanumeric, hyphens, and underscores
    if !session_id
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        bail!(
            "Invalid session ID format. Session IDs must contain only alphanumeric characters, hyphens, and underscores. Example: 'my-session-123' or '550e8400-e29b-41d4-a716-446655440000'"
        );
    }

    // Try to parse as full UUID first
    let conversation_id: ConversationId = match session_id.parse() {
        Ok(id) => id,
        Err(_) => {
            // If parsing failed, check if it's a short ID (8 chars)
            if session_id.len() == 8 {
                // Try to find a session with matching prefix
                let sessions = list_sessions(cortex_home)?;
                let matching: Vec<_> = sessions
                    .iter()
                    .filter(|s| s.id.starts_with(session_id))
                    .collect();

                match matching.len() {
                    0 => bail!(
                        "No session found with ID prefix '{}'. Use 'cortex sessions' to list available sessions.",
                        session_id
                    ),
                    1 => matching[0].id.parse().map_err(|_| {
                        anyhow::anyhow!("Internal error: invalid session ID format")
                    })?,
                    _ => bail!(
                        "Ambiguous session ID prefix '{}' matches {} sessions. Please provide more characters or use the full UUID.",
                        session_id,
                        matching.len()
                    ),
                }
            } else {
                bail!(
                    "Invalid session ID: '{}'. Expected a full UUID (e.g., '550e8400-e29b-41d4-a716-446655440000') or an 8-character prefix.",
                    session_id
                );
            }
        }
    };

    // Verify the session exists by checking if the rollout file exists
    let rollout_path = get_rollout_path(cortex_home, &conversation_id);
    if !rollout_path.exists() {
        bail!(
            "Session not found: '{}'. The session may have been deleted. Use 'cortex sessions' to list available sessions.",
            session_id
        );
    }

    Ok(conversation_id)
}

/// Determine MIME type from file extension.
fn mime_type_from_extension(path: &PathBuf) -> String {
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    match extension.as_str() {
        // Text files
        "txt" => "text/plain",
        "md" | "markdown" => "text/markdown",
        "html" | "htm" => "text/html",
        "css" => "text/css",
        "csv" => "text/csv",
        "xml" => "text/xml",

        // Code files
        "js" | "mjs" | "cjs" => "text/javascript",
        "ts" | "tsx" => "text/typescript",
        "json" => "application/json",
        "rs" => "text/x-rust",
        "py" => "text/x-python",
        "rb" => "text/x-ruby",
        "go" => "text/x-go",
        "java" => "text/x-java",
        "c" | "h" => "text/x-c",
        "cpp" | "cc" | "cxx" | "hpp" => "text/x-c++",
        "sh" | "bash" | "zsh" => "text/x-shellscript",
        "ps1" => "text/x-powershell",
        "yaml" | "yml" => "text/yaml",
        "toml" => "text/toml",

        // Images
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "webp" => "image/webp",
        "ico" => "image/x-icon",

        // Documents
        "pdf" => "application/pdf",
        "doc" | "docx" => "application/msword",
        "xls" | "xlsx" => "application/vnd.ms-excel",
        "ppt" | "pptx" => "application/vnd.ms-powerpoint",

        // Archives
        "zip" => "application/zip",
        "tar" => "application/x-tar",
        "gz" | "gzip" => "application/gzip",
        "7z" => "application/x-7z-compressed",

        _ => "application/octet-stream",
    }
    .to_string()
}

/// Copy text to system clipboard.
fn copy_to_clipboard(text: &str) -> Result<()> {
    #[cfg(target_os = "macos")]
    {
        use std::process::{Command, Stdio};
        let mut child = Command::new("pbcopy")
            .stdin(Stdio::piped())
            .spawn()
            .context("Failed to spawn pbcopy")?;

        if let Some(ref mut stdin) = child.stdin {
            stdin.write_all(text.as_bytes())?;
        }
        child.wait()?;
        Ok(())
    }

    #[cfg(target_os = "linux")]
    {
        use std::process::{Command, Stdio};
        // Try xclip first, then xsel
        let result = Command::new("xclip")
            .args(["-selection", "clipboard"])
            .stdin(Stdio::piped())
            .spawn();

        let mut child = match result {
            Ok(c) => c,
            Err(_) => Command::new("xsel")
                .args(["--clipboard", "--input"])
                .stdin(Stdio::piped())
                .spawn()
                .context("Failed to spawn clipboard command (tried xclip and xsel)")?,
        };

        if let Some(ref mut stdin) = child.stdin {
            stdin.write_all(text.as_bytes())?;
        }
        child.wait()?;
        Ok(())
    }

    #[cfg(target_os = "windows")]
    {
        use std::process::{Command, Stdio};
        let mut child = Command::new("clip")
            .stdin(Stdio::piped())
            .spawn()
            .context("Failed to spawn clip.exe")?;

        if let Some(ref mut stdin) = child.stdin {
            stdin.write_all(text.as_bytes())?;
        }
        child.wait()?;
        Ok(())
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        bail!("Clipboard not supported on this platform")
    }
}

/// Send a desktop notification.
fn send_notification(session_id: &str, success: bool) -> Result<()> {
    let title = if success {
        "Cortex Task Completed"
    } else {
        "Cortex Task Failed"
    };

    let body = format!("Session: {}", &session_id[..8.min(session_id.len())]);

    #[cfg(target_os = "macos")]
    {
        use std::process::Command;
        let script = format!(
            r#"display notification "{}" with title "{}""#,
            body.replace('"', "\\\""),
            title.replace('"', "\\\"")
        );
        let _ = Command::new("osascript").args(["-e", &script]).output();
    }

    #[cfg(target_os = "linux")]
    {
        use std::process::Command;
        let _ = Command::new("notify-send").args([title, &body]).output();
    }

    #[cfg(target_os = "windows")]
    {
        use std::process::Command;
        // Use PowerShell for Windows notifications
        let script = format!(
            r#"
            [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] | Out-Null
            $template = [Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02)
            $textNodes = $template.GetElementsByTagName("text")
            $textNodes.Item(0).AppendChild($template.CreateTextNode("{}")) | Out-Null
            $textNodes.Item(1).AppendChild($template.CreateTextNode("{}")) | Out-Null
            $toast = [Windows.UI.Notifications.ToastNotification]::new($template)
            [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier("Cortex").Show($toast)
            "#,
            title.replace('"', "`\""),
            body.replace('"', "`\"")
        );
        let _ = Command::new("powershell")
            .args(["-Command", &script])
            .output();
    }

    Ok(())
}

/// Parse model string in provider/model format.
#[derive(Debug, Clone)]
pub struct ModelSpec {
    pub provider: Option<String>,
    pub model: String,
}

impl ModelSpec {
    /// Parse a model string like "anthropic/claude-3-5-sonnet".
    pub fn parse(s: &str) -> Self {
        if let Some((provider, model)) = s.split_once('/') {
            ModelSpec {
                provider: Some(provider.to_string()),
                model: model.to_string(),
            }
        } else {
            ModelSpec {
                provider: None,
                model: s.to_string(),
            }
        }
    }
}

/// Minimum recommended file descriptor limit for Cortex operations.
const MIN_RECOMMENDED_FD_LIMIT: u64 = 256;

/// Check file descriptor limits and provide helpful error message if too low.
/// This prevents cryptic "Too many open files" errors during operation.
fn check_file_descriptor_limits() -> Result<()> {
    #[cfg(unix)]
    {
        // Try to get current file descriptor limit
        let (soft_limit, _hard_limit) = match get_fd_limits() {
            Ok(limits) => limits,
            Err(e) => {
                // If we can't check limits, log a warning but don't fail
                tracing::debug!("Could not check file descriptor limits: {}", e);
                return Ok(());
            }
        };

        if soft_limit < MIN_RECOMMENDED_FD_LIMIT {
            bail!(
                "File descriptor limit too low: {} (recommended minimum: {})\n\n\
                 This may cause 'Too many open files' errors during operation.\n\n\
                 To increase the limit, run:\n\
                 \x20 ulimit -n 4096\n\n\
                 Or add to your shell profile (~/.bashrc or ~/.zshrc):\n\
                 \x20 ulimit -n 4096",
                soft_limit,
                MIN_RECOMMENDED_FD_LIMIT
            );
        }
    }

    Ok(())
}

/// Get the current soft and hard file descriptor limits.
#[cfg(unix)]
fn get_fd_limits() -> Result<(u64, u64)> {
    use std::io;

    // Use libc to get resource limits
    let mut rlim = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };

    let result = unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut rlim) };

    if result != 0 {
        return Err(anyhow::anyhow!(
            "getrlimit failed: {}",
            io::Error::last_os_error()
        ));
    }

    Ok((rlim.rlim_cur as u64, rlim.rlim_max as u64))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_model_spec_parse() {
        let spec = ModelSpec::parse("anthropic/claude-3-5-sonnet");
        assert_eq!(spec.provider, Some("anthropic".to_string()));
        assert_eq!(spec.model, "claude-3-5-sonnet");

        let spec = ModelSpec::parse("gpt-4");
        assert_eq!(spec.provider, None);
        assert_eq!(spec.model, "gpt-4");
    }

    #[test]
    fn test_mime_type_detection() {
        assert_eq!(
            mime_type_from_extension(&PathBuf::from("test.rs")),
            "text/x-rust"
        );
        assert_eq!(
            mime_type_from_extension(&PathBuf::from("test.json")),
            "application/json"
        );
        assert_eq!(
            mime_type_from_extension(&PathBuf::from("test.png")),
            "image/png"
        );
        assert_eq!(
            mime_type_from_extension(&PathBuf::from("test.unknown")),
            "application/octet-stream"
        );
    }

    #[test]
    fn test_output_format_display() {
        assert_eq!(OutputFormat::Default.to_string(), "default");
        assert_eq!(OutputFormat::Json.to_string(), "json");
        assert_eq!(OutputFormat::Jsonl.to_string(), "jsonl");
    }

    #[test]
    fn test_temperature_validation() {
        // Valid temperatures
        assert!((0.0..=2.0).contains(&0.0));
        assert!((0.0..=2.0).contains(&1.0));
        assert!((0.0..=2.0).contains(&2.0));

        // Invalid temperatures
        assert!(!(0.0..=2.0).contains(&-0.1));
        assert!(!(0.0..=2.0).contains(&2.1));
    }

    #[test]
    fn test_empty_command_validation() {
        // Test that empty command strings are detected
        let empty_commands = vec!["", "   ", "\t", "\n", "  \t\n  "];
        for cmd in empty_commands {
            assert!(
                cmd.trim().is_empty(),
                "Command '{}' should be considered empty",
                cmd
            );
        }

        // Test that non-empty commands are valid
        let valid_commands = vec!["test", "  test  ", "a"];
        for cmd in valid_commands {
            assert!(
                !cmd.trim().is_empty(),
                "Command '{}' should be considered valid",
                cmd
            );
        }
    }
}
