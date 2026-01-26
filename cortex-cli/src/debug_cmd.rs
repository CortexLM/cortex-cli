//! Debug commands for Cortex CLI.
//!
//! Provides diagnostic and debugging functionality:
//! - Configuration inspection
//! - File metadata and MIME detection
//! - LSP server status
//! - Ripgrep availability
//! - Skill validation
//! - Snapshot inspection
//! - Path inspection
//! - Wait for conditions

use anyhow::{Result, bail};
use clap::Parser;
use cortex_common::dirs::get_cortex_home;
use cortex_protocol::num_format::format_bytes;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

/// Debug CLI for Cortex.
#[derive(Debug, Parser)]
pub struct DebugCli {
    #[command(subcommand)]
    pub subcommand: DebugSubcommand,
}

/// Debug subcommands.
#[derive(Debug, clap::Subcommand)]
pub enum DebugSubcommand {
    /// Show resolved configuration and config file locations.
    Config(ConfigArgs),

    /// Show file metadata, MIME type, and encoding.
    File(FileArgs),

    /// List and test LSP servers.
    Lsp(LspArgs),

    /// Check ripgrep availability and test search.
    Ripgrep(RipgrepArgs),

    /// Parse and validate a skill file.
    Skill(SkillArgs),

    /// Show snapshot status and diffs.
    Snapshot(SnapshotArgs),

    /// Show all Cortex paths.
    Paths(PathsArgs),

    /// Wait for a condition (useful for scripts).
    Wait(WaitArgs),
}

// =============================================================================
// Config subcommand
// =============================================================================

/// Arguments for config subcommand.
#[derive(Debug, Parser)]
pub struct ConfigArgs {
    /// Output as JSON.
    #[arg(long)]
    pub json: bool,

    /// Show environment variables related to Cortex.
    #[arg(long)]
    pub env: bool,

    /// Show differences between local and global config files.
    #[arg(long)]
    pub diff: bool,
}

/// Config debug output.
#[derive(Debug, Serialize)]
struct ConfigDebugOutput {
    resolved: ResolvedConfig,
    locations: ConfigLocations,
    #[serde(skip_serializing_if = "Option::is_none")]
    global_config_content: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    local_config_content: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    config_diff: Option<ConfigDiff>,
    #[serde(skip_serializing_if = "Option::is_none")]
    environment: Option<HashMap<String, String>>,
}

/// Configuration diff between local and global config.
#[derive(Debug, Serialize)]
struct ConfigDiff {
    /// Lines only in global config.
    only_in_global: Vec<String>,
    /// Lines only in local config.
    only_in_local: Vec<String>,
    /// Unified diff output.
    unified_diff: String,
}

/// Resolved configuration values.
#[derive(Debug, Serialize)]
struct ResolvedConfig {
    model: String,
    provider: String,
    cwd: PathBuf,
    cortex_home: PathBuf,
}

/// Config file locations.
#[derive(Debug, Serialize)]
struct ConfigLocations {
    global_config: PathBuf,
    global_config_exists: bool,
    local_config: Option<PathBuf>,
    local_config_exists: bool,
}

async fn run_config(args: ConfigArgs) -> Result<()> {
    let config = cortex_engine::Config::default();

    let global_config = config.cortex_home.join("config.toml");
    let local_config = std::env::current_dir()
        .ok()
        .map(|d| d.join(".cortex/config.toml"));

    let resolved = ResolvedConfig {
        model: config.model.clone(),
        provider: config.model_provider_id.clone(),
        cwd: config.cwd.clone(),
        cortex_home: config.cortex_home.clone(),
    };

    let global_config_exists = global_config.exists();
    let local_config_exists = local_config.as_ref().is_some_and(|p| p.exists());

    // Read config file contents if they exist
    let global_config_content = if global_config_exists {
        std::fs::read_to_string(&global_config).ok()
    } else {
        None
    };

    let local_config_content = if local_config_exists {
        local_config
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
    } else {
        None
    };

    let locations = ConfigLocations {
        global_config_exists,
        global_config,
        local_config_exists,
        local_config,
    };

    let environment = if args.env {
        let mut env_vars = HashMap::new();
        let cortex_vars = [
            "cortex_HOME",
            "cortex_MODEL",
            "cortex_PROVIDER",
            "cortex_API_KEY",
            "cortex_DEBUG",
            "cortex_LOG_LEVEL",
            "ANTHROPIC_API_KEY",
            "OPENAI_API_KEY",
            "GOOGLE_API_KEY",
            "MISTRAL_API_KEY",
            "GROQ_API_KEY",
            "XAI_API_KEY",
            "DEEPSEEK_API_KEY",
            "OLLAMA_HOST",
            "EDITOR",
            "VISUAL",
            "SHELL",
        ];
        for var in cortex_vars {
            if let Ok(val) = std::env::var(var) {
                // Mask API keys
                let display_val = if var.contains("API_KEY") || var.contains("SECRET") {
                    if val.len() > 8 {
                        format!("{}...{}", &val[..4], &val[val.len() - 4..])
                    } else {
                        "***".to_string()
                    }
                } else {
                    val
                };
                env_vars.insert(var.to_string(), display_val);
            }
        }
        Some(env_vars)
    } else {
        None
    };

    // Compute diff between global and local configs if requested
    let config_diff = if args.diff {
        compute_config_diff(
            global_config_content.as_deref(),
            local_config_content.as_deref(),
        )
    } else {
        None
    };

    let output = ConfigDebugOutput {
        resolved,
        locations,
        global_config_content,
        local_config_content,
        config_diff,
        environment,
    };

    if args.json {
        println!("{}", serde_json::to_string_pretty(&output)?);
    } else {
        println!("Resolved Configuration");
        println!("{}", "=".repeat(50));
        println!("  Model:       {}", output.resolved.model);
        println!("  Provider:    {}", output.resolved.provider);
        println!("  CWD:         {}", output.resolved.cwd.display());
        println!("  Cortex Home: {}", output.resolved.cortex_home.display());
        println!();

        println!("Config File Locations");
        println!("{}", "-".repeat(40));
        println!(
            "  Global: {} {}",
            output.locations.global_config.display(),
            if output.locations.global_config_exists {
                "(exists)"
            } else {
                "(not found)"
            }
        );
        if let Some(ref local) = output.locations.local_config {
            println!(
                "  Local:  {} {}",
                local.display(),
                if output.locations.local_config_exists {
                    "(exists)"
                } else {
                    "(not found)"
                }
            );
        }

        // Display global config content
        if let Some(ref content) = output.global_config_content {
            println!();
            println!("Global Config Content");
            println!("{}", "-".repeat(40));
            for line in content.lines() {
                println!("  {}", line);
            }
        }

        // Display local config content
        if let Some(ref content) = output.local_config_content {
            println!();
            println!("Local Config Content");
            println!("{}", "-".repeat(40));
            for line in content.lines() {
                println!("  {}", line);
            }
        }

        // Display config diff if requested
        if let Some(ref diff) = output.config_diff {
            println!();
            println!("Configuration Differences");
            println!("{}", "=".repeat(50));

            if diff.only_in_global.is_empty()
                && diff.only_in_local.is_empty()
                && diff.unified_diff.is_empty()
            {
                println!("  (no differences found)");
            } else {
                if !diff.only_in_global.is_empty() {
                    println!();
                    println!("Lines only in global config:");
                    println!("{}", "-".repeat(40));
                    for line in &diff.only_in_global {
                        println!("  - {}", line);
                    }
                }

                if !diff.only_in_local.is_empty() {
                    println!();
                    println!("Lines only in local config:");
                    println!("{}", "-".repeat(40));
                    for line in &diff.only_in_local {
                        println!("  + {}", line);
                    }
                }

                if !diff.unified_diff.is_empty() {
                    println!();
                    println!("Unified Diff:");
                    println!("{}", "-".repeat(40));
                    for line in diff.unified_diff.lines() {
                        println!("{}", line);
                    }
                }
            }
        }

        if let Some(ref env) = output.environment {
            println!();
            println!("Environment Variables");
            println!("{}", "-".repeat(40));
            if env.is_empty() {
                println!("  (no Cortex-related environment variables set)");
            } else {
                for (key, val) in env {
                    println!("  {key}={val}");
                }
            }
        }
    }

    Ok(())
}

/// Compute the difference between global and local config files.
fn compute_config_diff(
    global_content: Option<&str>,
    local_content: Option<&str>,
) -> Option<ConfigDiff> {
    use std::collections::HashSet;

    match (global_content, local_content) {
        (Some(global), Some(local)) => {
            let global_lines: HashSet<&str> =
                global.lines().filter(|l| !l.trim().is_empty()).collect();
            let local_lines: HashSet<&str> =
                local.lines().filter(|l| !l.trim().is_empty()).collect();

            let only_in_global: Vec<String> = global_lines
                .difference(&local_lines)
                .map(|s| s.to_string())
                .collect();

            let only_in_local: Vec<String> = local_lines
                .difference(&global_lines)
                .map(|s| s.to_string())
                .collect();

            // Generate unified diff
            let unified_diff = generate_unified_diff(global, local);

            Some(ConfigDiff {
                only_in_global,
                only_in_local,
                unified_diff,
            })
        }
        (Some(global), None) => {
            let only_in_global: Vec<String> = global
                .lines()
                .filter(|l| !l.trim().is_empty())
                .map(|s| s.to_string())
                .collect();

            Some(ConfigDiff {
                only_in_global,
                only_in_local: Vec::new(),
                unified_diff: String::from("(local config does not exist)"),
            })
        }
        (None, Some(local)) => {
            let only_in_local: Vec<String> = local
                .lines()
                .filter(|l| !l.trim().is_empty())
                .map(|s| s.to_string())
                .collect();

            Some(ConfigDiff {
                only_in_global: Vec::new(),
                only_in_local,
                unified_diff: String::from("(global config does not exist)"),
            })
        }
        (None, None) => Some(ConfigDiff {
            only_in_global: Vec::new(),
            only_in_local: Vec::new(),
            unified_diff: String::from("(neither global nor local config exists)"),
        }),
    }
}

/// Generate a simple unified diff between two strings.
fn generate_unified_diff(old: &str, new: &str) -> String {
    let old_lines: Vec<&str> = old.lines().collect();
    let new_lines: Vec<&str> = new.lines().collect();

    if old_lines == new_lines {
        return String::new();
    }

    let mut result = String::new();
    result.push_str("--- global config\n");
    result.push_str("+++ local config\n");

    // Simple line-by-line diff
    let max_len = old_lines.len().max(new_lines.len());
    let mut old_idx = 0;
    let mut new_idx = 0;

    while old_idx < old_lines.len() || new_idx < new_lines.len() {
        let old_line = old_lines.get(old_idx);
        let new_line = new_lines.get(new_idx);

        match (old_line, new_line) {
            (Some(o), Some(n)) if o == n => {
                result.push_str(&format!(" {}\n", o));
                old_idx += 1;
                new_idx += 1;
            }
            (Some(o), Some(n)) => {
                // Lines differ - check if it's a modification or insertion/deletion
                // Look ahead to see if the old line appears later in new
                let old_in_new_later = new_lines[new_idx..].contains(o);
                let new_in_old_later = old_lines[old_idx..].contains(n);

                if old_in_new_later && !new_in_old_later {
                    // New line was inserted
                    result.push_str(&format!("+{}\n", n));
                    new_idx += 1;
                } else if new_in_old_later && !old_in_new_later {
                    // Old line was deleted
                    result.push_str(&format!("-{}\n", o));
                    old_idx += 1;
                } else {
                    // Line was modified
                    result.push_str(&format!("-{}\n", o));
                    result.push_str(&format!("+{}\n", n));
                    old_idx += 1;
                    new_idx += 1;
                }
            }
            (Some(o), None) => {
                result.push_str(&format!("-{}\n", o));
                old_idx += 1;
            }
            (None, Some(n)) => {
                result.push_str(&format!("+{}\n", n));
                new_idx += 1;
            }
            (None, None) => break,
        }

        // Safety limit to avoid infinite loops
        if old_idx + new_idx > max_len * 2 + 10 {
            break;
        }
    }

    result
}

// =============================================================================
// File subcommand
// =============================================================================

/// Arguments for file subcommand.
#[derive(Debug, Parser)]
pub struct FileArgs {
    /// Path to the file to inspect.
    pub path: PathBuf,

    /// Output as JSON.
    #[arg(long)]
    pub json: bool,
}

/// File debug output.
#[derive(Debug, Serialize)]
struct FileDebugOutput {
    path: PathBuf,
    exists: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    metadata: Option<FileMetadata>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mime_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    encoding: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    is_binary: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

/// File metadata.
#[derive(Debug, Serialize)]
struct FileMetadata {
    size: u64,
    is_file: bool,
    is_dir: bool,
    is_symlink: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    symlink_target: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    modified: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    created: Option<String>,
    readonly: bool,
}

async fn run_file(args: FileArgs) -> Result<()> {
    let path = if args.path.is_absolute() {
        args.path.clone()
    } else {
        std::env::current_dir()?.join(&args.path)
    };

    let exists = path.exists();

    let (metadata, error) = if exists {
        // Use symlink_metadata to get info about the symlink itself, not the target
        match std::fs::symlink_metadata(&path) {
            Ok(meta) => {
                let modified = meta
                    .modified()
                    .ok()
                    .map(|t| chrono::DateTime::<chrono::Utc>::from(t).to_rfc3339());
                let created = meta
                    .created()
                    .ok()
                    .map(|t| chrono::DateTime::<chrono::Utc>::from(t).to_rfc3339());

                // Get symlink target if this is a symlink
                let symlink_target = if meta.file_type().is_symlink() {
                    std::fs::read_link(&path)
                        .ok()
                        .map(|p| p.display().to_string())
                } else {
                    None
                };

                (
                    Some(FileMetadata {
                        size: meta.len(),
                        is_file: meta.is_file(),
                        is_dir: meta.is_dir(),
                        is_symlink: meta.file_type().is_symlink(),
                        symlink_target,
                        modified,
                        created,
                        readonly: meta.permissions().readonly(),
                    }),
                    None,
                )
            }
            Err(e) => (None, Some(e.to_string())),
        }
    } else {
        (None, Some("File does not exist".to_string()))
    };

    // Detect MIME type from extension
    let mime_type = if exists && path.is_file() {
        path.extension()
            .and_then(|ext| ext.to_str())
            .map(guess_mime_type)
    } else {
        None
    };

    // Detect encoding and binary status
    let (encoding, is_binary) = if exists && path.is_file() {
        detect_encoding_and_binary(&path)
    } else {
        (None, None)
    };

    let output = FileDebugOutput {
        path,
        exists,
        metadata,
        mime_type,
        encoding,
        is_binary,
        error,
    };

    if args.json {
        println!("{}", serde_json::to_string_pretty(&output)?);
    } else {
        println!("File Debug Info");
        println!("{}", "=".repeat(50));
        println!("  Path:   {}", output.path.display());
        println!("  Exists: {}", output.exists);

        if let Some(ref meta) = output.metadata {
            println!();
            println!("Metadata");
            println!("{}", "-".repeat(40));
            println!("  Size:     {}", format_bytes(meta.size));
            println!(
                "  Type:     {}",
                if meta.is_file {
                    "file"
                } else if meta.is_dir {
                    "directory"
                } else if meta.is_symlink {
                    "symlink"
                } else {
                    "unknown"
                }
            );
            if let Some(ref target) = meta.symlink_target {
                println!("  Target:   {}", target);
            }
            println!("  Readonly: {}", meta.readonly);
            if let Some(ref modified) = meta.modified {
                println!("  Modified: {}", modified);
            }
            if let Some(ref created) = meta.created {
                println!("  Created:  {}", created);
            }
        }

        if let Some(ref mime) = output.mime_type {
            println!();
            println!("Content Detection");
            println!("{}", "-".repeat(40));
            println!("  MIME Type: {}", mime);
        }

        if let Some(ref enc) = output.encoding {
            println!("  Encoding:  {}", enc);
        }

        if let Some(binary) = output.is_binary {
            println!("  Binary:    {}", binary);
        }

        if let Some(ref err) = output.error {
            println!();
            println!("Error: {}", err);
        }
    }

    Ok(())
}

/// Guess MIME type from file extension.
fn guess_mime_type(ext: &str) -> String {
    match ext.to_lowercase().as_str() {
        // Text
        "txt" => "text/plain",
        "md" | "markdown" => "text/markdown",
        "html" | "htm" => "text/html",
        "css" => "text/css",
        "csv" => "text/csv",
        "xml" => "text/xml",
        // Code
        "rs" => "text/x-rust",
        "js" => "text/javascript",
        "ts" => "text/typescript",
        "jsx" => "text/jsx",
        "tsx" => "text/tsx",
        "py" => "text/x-python",
        "rb" => "text/x-ruby",
        "go" => "text/x-go",
        "java" => "text/x-java",
        "c" | "h" => "text/x-c",
        "cpp" | "hpp" | "cc" => "text/x-c++",
        "cs" => "text/x-csharp",
        "swift" => "text/x-swift",
        "kt" => "text/x-kotlin",
        "sh" | "bash" => "text/x-shellscript",
        "ps1" => "text/x-powershell",
        "sql" => "text/x-sql",
        // Config
        "json" => "application/json",
        "yaml" | "yml" => "text/yaml",
        "toml" => "text/toml",
        "ini" | "cfg" => "text/plain",
        // Images
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        // Documents
        "pdf" => "application/pdf",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        // Archives
        "zip" => "application/zip",
        "tar" => "application/x-tar",
        "gz" => "application/gzip",
        // Executables
        "exe" => "application/x-msdownload",
        "dll" => "application/x-msdownload",
        "so" => "application/x-sharedlib",
        "dylib" => "application/x-mach-binary",
        // Default
        _ => "application/octet-stream",
    }
    .to_string()
}

/// Detect encoding and binary status.
fn detect_encoding_and_binary(path: &PathBuf) -> (Option<String>, Option<bool>) {
    // Read first 8KB to check for binary content
    let Ok(file) = std::fs::File::open(path) else {
        return (None, None);
    };

    use std::io::Read;
    let mut reader = std::io::BufReader::new(file);
    let mut buffer = [0u8; 8192];
    let Ok(bytes_read) = reader.read(&mut buffer) else {
        return (None, None);
    };

    let sample = &buffer[..bytes_read];

    // Check for null bytes (common in binary files)
    let has_null = sample.contains(&0);

    // Check for UTF-8 BOM
    let has_utf8_bom = sample.starts_with(&[0xEF, 0xBB, 0xBF]);

    // Check for UTF-16 BOM
    let has_utf16_le_bom = sample.starts_with(&[0xFF, 0xFE]);
    let has_utf16_be_bom = sample.starts_with(&[0xFE, 0xFF]);

    let encoding = if has_utf8_bom {
        Some("UTF-8 (with BOM)".to_string())
    } else if has_utf16_le_bom {
        Some("UTF-16 LE".to_string())
    } else if has_utf16_be_bom {
        Some("UTF-16 BE".to_string())
    } else if !has_null && std::str::from_utf8(sample).is_ok() {
        Some("UTF-8".to_string())
    } else if has_null {
        Some("Binary".to_string())
    } else {
        Some("Unknown".to_string())
    };

    let is_binary = Some(has_null);

    (encoding, is_binary)
}

// =============================================================================
// LSP subcommand
// =============================================================================

/// Arguments for lsp subcommand.
#[derive(Debug, Parser)]
pub struct LspArgs {
    /// Test a specific LSP server.
    #[arg(long)]
    pub server: Option<String>,

    /// Test LSP connection for a specific file.
    #[arg(long)]
    pub file: Option<PathBuf>,

    /// Output as JSON.
    #[arg(long)]
    pub json: bool,
}

/// LSP server info.
#[derive(Debug, Serialize)]
struct LspServerInfo {
    name: String,
    language: String,
    command: String,
    installed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<PathBuf>,
}

/// LSP debug output.
#[derive(Debug, Serialize)]
struct LspDebugOutput {
    servers: Vec<LspServerInfo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    connection_test: Option<LspConnectionTest>,
}

/// LSP connection test result.
#[derive(Debug, Serialize)]
struct LspConnectionTest {
    server: String,
    success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    latency_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

async fn run_lsp(args: LspArgs) -> Result<()> {
    // Known LSP servers
    let known_servers = vec![
        ("rust-analyzer", "Rust", "rust-analyzer"),
        (
            "typescript-language-server",
            "TypeScript/JavaScript",
            "typescript-language-server",
        ),
        ("pyright", "Python", "pyright-langserver"),
        ("pylsp", "Python", "pylsp"),
        ("gopls", "Go", "gopls"),
        ("clangd", "C/C++", "clangd"),
        ("lua-language-server", "Lua", "lua-language-server"),
        ("marksman", "Markdown", "marksman"),
        ("yaml-language-server", "YAML", "yaml-language-server"),
        (
            "vscode-json-language-server",
            "JSON",
            "vscode-json-language-server",
        ),
        ("bash-language-server", "Bash", "bash-language-server"),
        ("taplo", "TOML", "taplo"),
        ("zls", "Zig", "zls"),
    ];

    let mut servers = Vec::new();

    for (name, language, command) in known_servers {
        let (installed, path, version) = check_command_installed(command).await;
        servers.push(LspServerInfo {
            name: name.to_string(),
            language: language.to_string(),
            command: command.to_string(),
            installed,
            version,
            path,
        });
    }

    // Filter if specific server requested
    if let Some(ref server_name) = args.server {
        servers.retain(|s| s.name.to_lowercase().contains(&server_name.to_lowercase()));
    }

    // Connection test placeholder (actual implementation would require LSP client)
    let connection_test = if args.server.is_some() || args.file.is_some() {
        let server = args.server.as_deref().unwrap_or("auto-detect");
        Some(LspConnectionTest {
            server: server.to_string(),
            success: false,
            latency_ms: None,
            error: Some("LSP connection testing not yet implemented".to_string()),
        })
    } else {
        None
    };

    let output = LspDebugOutput {
        servers,
        connection_test,
    };

    if args.json {
        println!("{}", serde_json::to_string_pretty(&output)?);
    } else {
        println!("LSP Servers");
        println!("{}", "=".repeat(60));
        println!("{:<30} {:<15} {:<10}", "Server", "Language", "Status");
        println!("{}", "-".repeat(60));

        for server in &output.servers {
            let status = if server.installed {
                "installed"
            } else {
                "not found"
            };
            println!("{:<30} {:<15} {:<10}", server.name, server.language, status);
            if let Some(ref path) = server.path {
                println!("    Path: {}", path.display());
            }
            if let Some(ref version) = server.version {
                println!("    Version: {}", version);
            }
        }

        if let Some(ref test) = output.connection_test {
            println!();
            println!("Connection Test: {}", test.server);
            println!("{}", "-".repeat(40));
            println!("  Success: {}", test.success);
            if let Some(latency) = test.latency_ms {
                println!("  Latency: {}ms", latency);
            }
            if let Some(ref error) = test.error {
                println!("  Error: {}", error);
            }
        }
    }

    Ok(())
}

/// Check if a command is installed and get its path/version.
async fn check_command_installed(command: &str) -> (bool, Option<PathBuf>, Option<String>) {
    #[cfg(windows)]
    let which_cmd = "where";
    #[cfg(not(windows))]
    let which_cmd = "which";

    let output = tokio::process::Command::new(which_cmd)
        .arg(command)
        .output()
        .await;

    match output {
        Ok(out) if out.status.success() => {
            let path_str = String::from_utf8_lossy(&out.stdout);
            let path = path_str.lines().next().map(|s| PathBuf::from(s.trim()));

            // Try to get version
            let version = tokio::process::Command::new(command)
                .arg("--version")
                .output()
                .await
                .ok()
                .and_then(|v| {
                    if v.status.success() {
                        let ver = String::from_utf8_lossy(&v.stdout);
                        ver.lines().next().map(|s| s.trim().to_string())
                    } else {
                        None
                    }
                });

            (true, path, version)
        }
        _ => (false, None, None),
    }
}

// =============================================================================
// Ripgrep subcommand
// =============================================================================

/// Arguments for ripgrep subcommand.
#[derive(Debug, Parser)]
pub struct RipgrepArgs {
    /// Test search with a pattern.
    #[arg(long)]
    pub test: Option<String>,

    /// Directory to search in for test.
    #[arg(long)]
    pub dir: Option<PathBuf>,

    /// Output as JSON.
    #[arg(long)]
    pub json: bool,
}

/// Ripgrep debug output.
#[derive(Debug, Serialize)]
struct RipgrepDebugOutput {
    available: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    test_result: Option<RipgrepTestResult>,
}

/// Ripgrep test result.
#[derive(Debug, Serialize)]
struct RipgrepTestResult {
    pattern: String,
    directory: PathBuf,
    matches_found: usize,
    duration_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

async fn run_ripgrep(args: RipgrepArgs) -> Result<()> {
    let (available, path, version) = check_command_installed("rg").await;

    let test_result = if let Some(pattern) = args.test {
        let dir = args
            .dir
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));

        if available {
            let start = std::time::Instant::now();
            let output = tokio::process::Command::new("rg")
                .args(["--count", "--no-heading", &pattern])
                .current_dir(&dir)
                .output()
                .await;

            let duration_ms = start.elapsed().as_millis() as u64;

            match output {
                Ok(out) => {
                    let stdout = String::from_utf8_lossy(&out.stdout);
                    let matches: usize = stdout
                        .lines()
                        .filter_map(|line| {
                            line.rsplit(':')
                                .next()
                                .and_then(|n| n.parse::<usize>().ok())
                        })
                        .sum();

                    Some(RipgrepTestResult {
                        pattern,
                        directory: dir,
                        matches_found: matches,
                        duration_ms,
                        error: None,
                    })
                }
                Err(e) => Some(RipgrepTestResult {
                    pattern,
                    directory: dir,
                    matches_found: 0,
                    duration_ms,
                    error: Some(e.to_string()),
                }),
            }
        } else {
            Some(RipgrepTestResult {
                pattern,
                directory: dir,
                matches_found: 0,
                duration_ms: 0,
                error: Some("ripgrep not installed".to_string()),
            })
        }
    } else {
        None
    };

    let output = RipgrepDebugOutput {
        available,
        version,
        path,
        test_result,
    };

    if args.json {
        println!("{}", serde_json::to_string_pretty(&output)?);
    } else {
        println!("Ripgrep Status");
        println!("{}", "=".repeat(50));
        println!(
            "  Available: {}",
            if output.available { "yes" } else { "no" }
        );
        if let Some(ref path) = output.path {
            println!("  Path:      {}", path.display());
        }
        if let Some(ref version) = output.version {
            println!("  Version:   {}", version);
        }

        if let Some(ref test) = output.test_result {
            println!();
            println!("Search Test");
            println!("{}", "-".repeat(40));
            println!("  Pattern:   {}", test.pattern);
            println!("  Directory: {}", test.directory.display());
            println!("  Matches:   {}", test.matches_found);
            println!("  Duration:  {}ms", test.duration_ms);
            if let Some(ref error) = test.error {
                println!("  Error:     {}", error);
            }
        }

        if !output.available {
            println!();
            println!("To install ripgrep:");
            println!("  macOS:   brew install ripgrep");
            println!("  Linux:   apt install ripgrep / dnf install ripgrep");
            println!("  Windows: winget install BurntSushi.ripgrep.MSVC");
        }
    }

    Ok(())
}

// =============================================================================
// Skill subcommand
// =============================================================================

/// Arguments for skill subcommand.
#[derive(Debug, Parser)]
pub struct SkillArgs {
    /// Name or path of the skill to validate.
    pub name: String,

    /// Output as JSON.
    #[arg(long)]
    pub json: bool,
}

/// Skill debug output.
#[derive(Debug, Serialize)]
struct SkillDebugOutput {
    name: String,
    path: Option<PathBuf>,
    found: bool,
    valid: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    definition: Option<SkillDefinition>,
    errors: Vec<String>,
    warnings: Vec<String>,
}

/// Skill definition (simplified).
#[derive(Debug, Serialize, Deserialize)]
struct SkillDefinition {
    #[serde(default)]
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    author: Option<String>,
    #[serde(default)]
    commands: Vec<SkillCommand>,
}

/// Skill command definition.
#[derive(Debug, Serialize, Deserialize)]
struct SkillCommand {
    name: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    command: Option<String>,
}

async fn run_skill(args: SkillArgs) -> Result<()> {
    let cortex_home = get_cortex_home_or_default();
    let skills_dir = cortex_home.join("skills");

    // Try to find the skill
    let skill_path = if PathBuf::from(&args.name).exists() {
        Some(PathBuf::from(&args.name))
    } else if skills_dir.join(&args.name).exists() {
        Some(skills_dir.join(&args.name))
    } else if skills_dir.join(format!("{}.yaml", &args.name)).exists() {
        Some(skills_dir.join(format!("{}.yaml", &args.name)))
    } else if skills_dir.join(format!("{}.yml", &args.name)).exists() {
        Some(skills_dir.join(format!("{}.yml", &args.name)))
    } else if skills_dir.join(format!("{}.toml", &args.name)).exists() {
        Some(skills_dir.join(format!("{}.toml", &args.name)))
    } else {
        None
    };

    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let mut definition = None;
    let mut valid = false;

    if let Some(ref path) = skill_path
        && path.exists()
    {
        match std::fs::read_to_string(path) {
            Ok(content) => {
                // Try YAML first, then TOML
                let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
                let parse_result: Result<SkillDefinition, String> = match ext {
                    "yaml" | "yml" => serde_yaml::from_str(&content).map_err(|e| e.to_string()),
                    "toml" => toml::from_str(&content).map_err(|e| e.to_string()),
                    _ => {
                        // Try YAML first, then TOML
                        serde_yaml::from_str(&content)
                            .map_err(|e| e.to_string())
                            .or_else(|yaml_err| {
                                toml::from_str(&content).map_err(|_| yaml_err) // Preserve YAML error since YAML is tried first
                            })
                    }
                };

                match parse_result {
                    Ok(def) => {
                        // Validate the definition
                        if def.name.is_empty() {
                            warnings.push("Skill name is empty".to_string());
                        }
                        if def.description.is_empty() {
                            warnings.push("Skill description is empty".to_string());
                        }
                        if def.commands.is_empty() {
                            warnings.push("Skill has no commands".to_string());
                        }
                        for cmd in &def.commands {
                            if cmd.command.is_none() {
                                warnings
                                    .push(format!("Command '{}' has no command defined", cmd.name));
                            }
                        }
                        valid = errors.is_empty();
                        definition = Some(def);
                    }
                    Err(e) => {
                        errors.push(format!("Parse error: {}", e));
                    }
                }
            }
            Err(e) => {
                errors.push(format!("Read error: {}", e));
            }
        }
    }

    let output = SkillDebugOutput {
        name: args.name.clone(),
        path: skill_path.clone(),
        found: skill_path.is_some(),
        valid,
        definition,
        errors,
        warnings,
    };

    if args.json {
        println!("{}", serde_json::to_string_pretty(&output)?);
    } else {
        println!("Skill Debug: {}", output.name);
        println!("{}", "=".repeat(50));
        println!("  Found: {}", output.found);
        if let Some(ref path) = output.path {
            println!("  Path:  {}", path.display());
        }
        println!("  Valid: {}", output.valid);

        if let Some(ref def) = output.definition {
            println!();
            println!("Definition");
            println!("{}", "-".repeat(40));
            println!("  Name:        {}", def.name);
            println!("  Description: {}", def.description);
            if let Some(ref version) = def.version {
                println!("  Version:     {}", version);
            }
            if let Some(ref author) = def.author {
                println!("  Author:      {}", author);
            }
            println!("  Commands:    {}", def.commands.len());
            for cmd in &def.commands {
                println!("    - {}", cmd.name);
            }
        }

        if !output.errors.is_empty() {
            println!();
            println!("Errors");
            println!("{}", "-".repeat(40));
            for error in &output.errors {
                println!("  \u{2717} {}", error);
            }
        }

        if !output.warnings.is_empty() {
            println!();
            println!("Warnings");
            println!("{}", "-".repeat(40));
            for warning in &output.warnings {
                println!("  \u{26A0} {}", warning);
            }
        }
    }

    Ok(())
}

// =============================================================================
// Snapshot subcommand
// =============================================================================

/// Arguments for snapshot subcommand.
#[derive(Debug, Parser)]
pub struct SnapshotArgs {
    /// Session ID to inspect snapshots for.
    #[arg(long)]
    pub session: Option<String>,

    /// Show diff between snapshots.
    #[arg(long)]
    pub diff: bool,

    /// Output as JSON.
    #[arg(long)]
    pub json: bool,
}

/// Snapshot debug output.
#[derive(Debug, Serialize)]
struct SnapshotDebugOutput {
    snapshots_dir: PathBuf,
    snapshots_dir_exists: bool,
    snapshot_count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    session_snapshots: Option<Vec<SnapshotInfo>>,
    total_size_bytes: u64,
}

/// Snapshot info.
#[derive(Debug, Serialize)]
struct SnapshotInfo {
    id: String,
    timestamp: String,
    size_bytes: u64,
}

async fn run_snapshot(args: SnapshotArgs) -> Result<()> {
    let cortex_home = get_cortex_home_or_default();
    let snapshots_dir = cortex_home.join("snapshots");

    let snapshots_dir_exists = snapshots_dir.exists();
    let mut snapshot_count = 0;
    let mut total_size_bytes = 0u64;
    let mut session_snapshots = None;

    if snapshots_dir_exists {
        // Count all snapshots
        if let Ok(entries) = std::fs::read_dir(&snapshots_dir) {
            for entry in entries.flatten() {
                if entry.path().is_file() {
                    snapshot_count += 1;
                    if let Ok(meta) = entry.metadata() {
                        total_size_bytes += meta.len();
                    }
                }
            }
        }

        // Get session-specific snapshots
        if let Some(ref session_id) = args.session {
            let mut snapshots = Vec::new();
            if let Ok(entries) = std::fs::read_dir(&snapshots_dir) {
                for entry in entries.flatten() {
                    let filename = entry.file_name().to_string_lossy().to_string();
                    if filename.contains(session_id)
                        && let Ok(meta) = entry.metadata()
                    {
                        let modified = meta
                            .modified()
                            .ok()
                            .map(|t| chrono::DateTime::<chrono::Utc>::from(t).to_rfc3339())
                            .unwrap_or_else(|| "unknown".to_string());

                        snapshots.push(SnapshotInfo {
                            id: filename,
                            timestamp: modified,
                            size_bytes: meta.len(),
                        });
                    }
                }
            }
            snapshots.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
            session_snapshots = Some(snapshots);
        }
    }

    let output = SnapshotDebugOutput {
        snapshots_dir: snapshots_dir.clone(),
        snapshots_dir_exists,
        snapshot_count,
        session_snapshots,
        total_size_bytes,
    };

    if args.json {
        println!("{}", serde_json::to_string_pretty(&output)?);
    } else {
        println!("Snapshot Status");
        println!("{}", "=".repeat(50));
        println!("  Directory: {}", output.snapshots_dir.display());
        println!(
            "  Exists:    {}",
            if output.snapshots_dir_exists {
                "yes"
            } else {
                "no"
            }
        );
        println!("  Count:     {}", output.snapshot_count);
        println!("  Total Size: {}", format_bytes(output.total_size_bytes));

        if let Some(ref snapshots) = output.session_snapshots {
            println!();
            println!("Session Snapshots");
            println!("{}", "-".repeat(40));
            if snapshots.is_empty() {
                println!("  (no snapshots found for session)");
            } else {
                for snap in snapshots {
                    println!(
                        "  {} ({}) - {}",
                        snap.id,
                        format_bytes(snap.size_bytes),
                        snap.timestamp
                    );
                }
            }
        }

        if args.diff {
            println!();
            println!("Diff");
            println!("{}", "-".repeat(40));
            println!("  (snapshot diff not yet implemented)");
        }
    }

    Ok(())
}

// =============================================================================
// Paths subcommand
// =============================================================================

/// Arguments for paths subcommand.
#[derive(Debug, Parser)]
pub struct PathsArgs {
    /// Output as JSON.
    #[arg(long)]
    pub json: bool,
}

/// Paths debug output.
#[derive(Debug, Serialize)]
struct PathsDebugOutput {
    cortex_home: PathInfo,
    config_dir: PathInfo,
    data_dir: PathInfo,
    cache_dir: PathInfo,
    sessions_dir: PathInfo,
    plugins_dir: PathInfo,
    skills_dir: PathInfo,
    agents_dir: PathInfo,
    mcp_dir: PathInfo,
    logs_dir: PathInfo,
    snapshots_dir: PathInfo,
    temp_dir: PathInfo,
}

/// Path info.
#[derive(Debug, Serialize)]
struct PathInfo {
    path: PathBuf,
    exists: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    size_bytes: Option<u64>,
}

impl PathInfo {
    fn new(path: PathBuf) -> Self {
        let exists = path.exists();
        let size_bytes = if exists && path.is_dir() {
            dir_size(&path).ok()
        } else if exists {
            std::fs::metadata(&path).ok().map(|m| m.len())
        } else {
            None
        };
        Self {
            path,
            exists,
            size_bytes,
        }
    }
}

/// Calculate directory size.
fn dir_size(path: &PathBuf) -> Result<u64> {
    let mut total = 0;
    if path.is_dir() {
        for entry in std::fs::read_dir(path)? {
            let entry = entry?;
            let meta = entry.metadata()?;
            if meta.is_dir() {
                total += dir_size(&entry.path())?;
            } else {
                total += meta.len();
            }
        }
    }
    Ok(total)
}

async fn run_paths(args: PathsArgs) -> Result<()> {
    let cortex_home = get_cortex_home_or_default();

    let output = PathsDebugOutput {
        cortex_home: PathInfo::new(cortex_home.clone()),
        config_dir: PathInfo::new(cortex_home.clone()),
        data_dir: PathInfo::new(cortex_home.clone()),
        cache_dir: PathInfo::new(cortex_home.join("cache")),
        sessions_dir: PathInfo::new(cortex_home.join("sessions")),
        plugins_dir: PathInfo::new(cortex_home.join("plugins")),
        skills_dir: PathInfo::new(cortex_home.join("skills")),
        agents_dir: PathInfo::new(cortex_home.join("agents")),
        mcp_dir: PathInfo::new(cortex_home.join("mcp")),
        logs_dir: PathInfo::new(cortex_home.join("logs")),
        snapshots_dir: PathInfo::new(cortex_home.join("snapshots")),
        temp_dir: PathInfo::new(std::env::temp_dir().join("Cortex")),
    };

    if args.json {
        println!("{}", serde_json::to_string_pretty(&output)?);
    } else {
        println!("Cortex Paths");
        println!("{}", "=".repeat(70));
        println!("{:<20} {:<40} {:>8}", "Directory", "Path", "Status");
        println!("{}", "-".repeat(70));

        let paths = [
            ("Cortex Home", &output.cortex_home),
            ("Config", &output.config_dir),
            ("Data", &output.data_dir),
            ("Cache", &output.cache_dir),
            ("Sessions", &output.sessions_dir),
            ("Plugins", &output.plugins_dir),
            ("Skills", &output.skills_dir),
            ("Agents", &output.agents_dir),
            ("MCP", &output.mcp_dir),
            ("Logs", &output.logs_dir),
            ("Snapshots", &output.snapshots_dir),
            ("Temp", &output.temp_dir),
        ];

        for (name, info) in paths {
            let status = if info.exists { "exists" } else { "missing" };
            let path_display = info.path.display().to_string();
            let path_truncated = if path_display.len() > 38 {
                format!("...{}", &path_display[path_display.len() - 35..])
            } else {
                path_display
            };
            println!("{:<20} {:<40} {:>8}", name, path_truncated, status);
            if let Some(size) = info.size_bytes
                && size > 0
            {
                println!("{:>62}", format!("({} )", format_bytes(size)));
            }
        }
    }

    Ok(())
}

// =============================================================================
// Wait subcommand
// =============================================================================

/// Arguments for wait subcommand.
#[derive(Debug, Parser)]
pub struct WaitArgs {
    /// Wait for LSP to be ready (default: rust-analyzer).
    #[arg(long)]
    pub lsp_ready: bool,

    /// LSP server to wait for (e.g., rust-analyzer, typescript-language-server, pyright, gopls).
    #[arg(long, default_value = "rust-analyzer")]
    pub lsp_server: String,

    /// Wait for server to be ready.
    #[arg(long)]
    pub server_ready: bool,

    /// Server URL to check (default: http://127.0.0.1:3000).
    #[arg(long, default_value = "http://127.0.0.1:3000")]
    pub server_url: String,

    /// Timeout in seconds.
    #[arg(long, default_value = "30")]
    pub timeout: u64,

    /// Check interval in milliseconds.
    #[arg(long, default_value = "500")]
    pub interval: u64,

    /// Output as JSON.
    #[arg(long)]
    pub json: bool,
}

/// Wait result output.
#[derive(Debug, Serialize)]
struct WaitResult {
    condition: String,
    success: bool,
    waited_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

async fn run_wait(args: WaitArgs) -> Result<()> {
    let start = std::time::Instant::now();
    let timeout = Duration::from_secs(args.timeout);
    let interval = Duration::from_millis(args.interval);

    let (condition, success, error) = if args.lsp_ready {
        // Wait for LSP - check if the specified LSP server is available
        let condition = format!("lsp_ready ({})", args.lsp_server);
        let mut success = false;
        let mut error = None;

        while start.elapsed() < timeout {
            let (available, _, _) = check_command_installed(&args.lsp_server).await;
            if available {
                success = true;
                break;
            }
            tokio::time::sleep(interval).await;
        }

        if !success {
            error = Some(format!("Timeout waiting for LSP: {}", args.lsp_server));
        }

        (condition, success, error)
    } else if args.server_ready {
        // Wait for HTTP server
        let condition = format!("server_ready ({})", args.server_url);
        let mut success = false;
        let mut error = None;

        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(5))
            .build()?;

        while start.elapsed() < timeout {
            match client.get(&args.server_url).send().await {
                Ok(response)
                    if response.status().is_success() || response.status().is_client_error() =>
                {
                    // Server is responding (even 4xx means it's up)
                    success = true;
                    break;
                }
                _ => {
                    tokio::time::sleep(interval).await;
                }
            }
        }

        if !success {
            error = Some(format!("Timeout waiting for server at {}", args.server_url));
        }

        (condition, success, error)
    } else {
        bail!("No condition specified. Use --lsp-ready or --server-ready");
    };

    let waited_ms = start.elapsed().as_millis() as u64;

    let result = WaitResult {
        condition,
        success,
        waited_ms,
        error,
    };

    if args.json {
        println!("{}", serde_json::to_string_pretty(&result)?);
    } else {
        println!("Wait Result");
        println!("{}", "=".repeat(40));
        println!("  Condition: {}", result.condition);
        println!("  Success:   {}", result.success);
        println!("  Waited:    {}ms", result.waited_ms);
        if let Some(ref err) = result.error {
            println!("  Error:     {}", err);
        }
    }

    if !result.success {
        std::process::exit(1);
    }

    Ok(())
}

// =============================================================================
// Main entry point
// =============================================================================

/// Get the Cortex home directory, with fallback.
fn get_cortex_home_or_default() -> PathBuf {
    get_cortex_home().unwrap_or_else(|| PathBuf::from(".cortex"))
}

impl DebugCli {
    /// Run the debug command.
    pub async fn run(self) -> Result<()> {
        match self.subcommand {
            DebugSubcommand::Config(args) => run_config(args).await,
            DebugSubcommand::File(args) => run_file(args).await,
            DebugSubcommand::Lsp(args) => run_lsp(args).await,
            DebugSubcommand::Ripgrep(args) => run_ripgrep(args).await,
            DebugSubcommand::Skill(args) => run_skill(args).await,
            DebugSubcommand::Snapshot(args) => run_snapshot(args).await,
            DebugSubcommand::Paths(args) => run_paths(args).await,
            DebugSubcommand::Wait(args) => run_wait(args).await,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_guess_mime_type() {
        assert_eq!(guess_mime_type("rs"), "text/x-rust");
        assert_eq!(guess_mime_type("json"), "application/json");
        assert_eq!(guess_mime_type("png"), "image/png");
        assert_eq!(guess_mime_type("unknown"), "application/octet-stream");
    }

    #[test]
    fn test_format_bytes() {
        assert_eq!(format_bytes(500), "500 B");
        assert_eq!(format_bytes(1024), "1.0 KB");
        assert_eq!(format_bytes(1048576), "1.0 MB");
    }

    #[test]
    fn test_compute_config_diff_both_exist() {
        let global = "model = \"gpt-4\"\nprovider = \"openai\"";
        let local = "model = \"claude-3\"\nprovider = \"anthropic\"";

        let diff = compute_config_diff(Some(global), Some(local)).unwrap();
        assert!(!diff.only_in_global.is_empty());
        assert!(!diff.only_in_local.is_empty());
        assert!(!diff.unified_diff.is_empty());
    }

    #[test]
    fn test_compute_config_diff_identical() {
        let content = "model = \"gpt-4\"\nprovider = \"openai\"";

        let diff = compute_config_diff(Some(content), Some(content)).unwrap();
        assert!(diff.only_in_global.is_empty());
        assert!(diff.only_in_local.is_empty());
        // Unified diff should be empty when files are identical
        assert!(diff.unified_diff.is_empty());
    }

    #[test]
    fn test_compute_config_diff_only_global() {
        let global = "model = \"gpt-4\"";

        let diff = compute_config_diff(Some(global), None).unwrap();
        assert!(!diff.only_in_global.is_empty());
        assert!(diff.only_in_local.is_empty());
        assert!(diff.unified_diff.contains("local config does not exist"));
    }

    #[test]
    fn test_compute_config_diff_only_local() {
        let local = "model = \"claude-3\"";

        let diff = compute_config_diff(None, Some(local)).unwrap();
        assert!(diff.only_in_global.is_empty());
        assert!(!diff.only_in_local.is_empty());
        assert!(diff.unified_diff.contains("global config does not exist"));
    }

    #[test]
    fn test_compute_config_diff_neither_exist() {
        let diff = compute_config_diff(None, None).unwrap();
        assert!(diff.only_in_global.is_empty());
        assert!(diff.only_in_local.is_empty());
        assert!(diff.unified_diff.contains("neither"));
    }

    #[test]
    fn test_generate_unified_diff() {
        let old = "line1\nline2\nline3";
        let new = "line1\nmodified\nline3";

        let diff = generate_unified_diff(old, new);
        assert!(diff.contains("--- global config"));
        assert!(diff.contains("+++ local config"));
        assert!(diff.contains("-line2"));
        assert!(diff.contains("+modified"));
    }
}
