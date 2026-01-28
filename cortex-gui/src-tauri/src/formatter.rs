//! Formatter integration for Cortex Desktop
//!
//! This module provides code formatting capabilities via Prettier and other formatters.
//! It detects configuration files, runs formatters, and handles formatting requests.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tracing::{debug, error, info};

use crate::process_utils;

/// Supported formatter types
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum FormatterType {
    Prettier,
    Rustfmt,
    Black,
    Gofmt,
    ClangFormat,
    Biome,
    Deno,
}

impl std::fmt::Display for FormatterType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FormatterType::Prettier => write!(f, "prettier"),
            FormatterType::Rustfmt => write!(f, "rustfmt"),
            FormatterType::Black => write!(f, "black"),
            FormatterType::Gofmt => write!(f, "gofmt"),
            FormatterType::ClangFormat => write!(f, "clang-format"),
            FormatterType::Biome => write!(f, "biome"),
            FormatterType::Deno => write!(f, "deno"),
        }
    }
}

/// Prettier configuration file names (in order of precedence)
pub const PRETTIER_CONFIG_FILES: &[&str] = &[
    ".prettierrc",
    ".prettierrc.json",
    ".prettierrc.json5",
    ".prettierrc.yaml",
    ".prettierrc.yml",
    ".prettierrc.toml",
    ".prettierrc.js",
    ".prettierrc.cjs",
    ".prettierrc.mjs",
    ".prettierrc.ts",
    ".prettierrc.cts",
    ".prettierrc.mts",
    "prettier.config.js",
    "prettier.config.cjs",
    "prettier.config.mjs",
    "prettier.config.ts",
    "prettier.config.cts",
    "prettier.config.mts",
];

/// Request to format content
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FormatRequest {
    /// The content to format
    pub content: String,
    /// File path (used for language detection and config lookup)
    pub file_path: String,
    /// Working directory for the formatter
    pub working_directory: Option<String>,
    /// Optional parser override
    pub parser: Option<String>,
    /// Format only selection (start, end)
    pub range: Option<FormatRange>,
    /// Formatter options
    pub options: Option<FormatterOptions>,
}

/// Range for partial formatting
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FormatRange {
    pub start_line: u32,
    pub end_line: u32,
}

/// Formatter options that can be passed
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct FormatterOptions {
    pub tab_width: Option<u32>,
    pub use_tabs: Option<bool>,
    pub print_width: Option<u32>,
    pub single_quote: Option<bool>,
    pub trailing_comma: Option<String>,
    pub bracket_spacing: Option<bool>,
    pub semi: Option<bool>,
    pub jsx_single_quote: Option<bool>,
    pub arrow_parens: Option<String>,
    pub prose_wrap: Option<String>,
    pub end_of_line: Option<String>,
}

/// Result of a format operation
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FormatResult {
    /// Formatted content
    pub content: String,
    /// Whether the content was changed
    pub changed: bool,
    /// Formatter that was used
    pub formatter: FormatterType,
    /// Any warnings during formatting
    pub warnings: Vec<String>,
}

/// Detected configuration information
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigInfo {
    /// Path to the detected config file (if any)
    pub config_path: Option<String>,
    /// Whether prettier is available
    pub prettier_available: bool,
    /// Detected prettier version
    pub prettier_version: Option<String>,
    /// List of available formatters for the file type
    pub available_formatters: Vec<FormatterType>,
    /// Whether an ignore file exists
    pub has_ignore_file: bool,
    /// Ignore file path
    pub ignore_path: Option<String>,
}

/// Information about formatter availability
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FormatterInfo {
    pub formatter: FormatterType,
    pub available: bool,
    pub version: Option<String>,
    pub path: Option<String>,
}

/// Get the appropriate parser for a file extension
fn get_parser_for_extension(ext: &str) -> Option<&'static str> {
    match ext.to_lowercase().as_str() {
        "js" | "jsx" | "mjs" | "cjs" => Some("babel"),
        "ts" | "tsx" | "mts" | "cts" => Some("typescript"),
        "json" | "jsonc" => Some("json"),
        "json5" => Some("json5"),
        "css" => Some("css"),
        "scss" => Some("scss"),
        "less" => Some("less"),
        "html" | "htm" => Some("html"),
        "vue" => Some("vue"),
        "svelte" => Some("svelte"),
        "md" | "mdx" | "markdown" => Some("markdown"),
        "yaml" | "yml" => Some("yaml"),
        "xml" | "svg" => Some("html"),
        "graphql" | "gql" => Some("graphql"),
        "php" => Some("php"),
        _ => None,
    }
}

/// Get available formatters for a file type
fn get_formatters_for_language(language: &str) -> Vec<FormatterType> {
    match language {
        "typescript" | "javascript" | "typescriptreact" | "javascriptreact" => {
            vec![
                FormatterType::Prettier,
                FormatterType::Biome,
                FormatterType::Deno,
            ]
        }
        "json" | "jsonc" => {
            vec![
                FormatterType::Prettier,
                FormatterType::Biome,
                FormatterType::Deno,
            ]
        }
        "html" | "css" | "scss" | "less" => {
            vec![FormatterType::Prettier]
        }
        "markdown" | "mdx" => {
            vec![FormatterType::Prettier, FormatterType::Deno]
        }
        "yaml" => {
            vec![FormatterType::Prettier]
        }
        "rust" => {
            vec![FormatterType::Rustfmt]
        }
        "python" => {
            vec![FormatterType::Black]
        }
        "go" => {
            vec![FormatterType::Gofmt]
        }
        "c" | "cpp" | "objc" | "objcpp" => {
            vec![FormatterType::ClangFormat]
        }
        _ => vec![],
    }
}

/// Check if prettier is available in the system or project
async fn check_prettier_available(
    working_dir: Option<&Path>,
) -> (bool, Option<String>, Option<String>) {
    // Try npx prettier first (project-local)
    let npx_result = process_utils::async_command(if cfg!(windows) { "npx.cmd" } else { "npx" })
        .args(["prettier", "--version"])
        .current_dir(working_dir.unwrap_or(Path::new(".")))
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .await;

    if let Ok(output) = npx_result {
        if output.status.success() {
            let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
            return (true, Some(version), Some("npx".to_string()));
        }
    }

    // Try global prettier
    let global_result = process_utils::async_command(if cfg!(windows) {
        "prettier.cmd"
    } else {
        "prettier"
    })
    .arg("--version")
    .stdout(Stdio::piped())
    .stderr(Stdio::null())
    .output()
    .await;

    if let Ok(output) = global_result {
        if output.status.success() {
            let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
            return (true, Some(version), Some("global".to_string()));
        }
    }

    (false, None, None)
}

/// Find prettier config file in directory hierarchy
fn find_prettier_config(start_path: &Path) -> Option<PathBuf> {
    let mut current = if start_path.is_file() {
        start_path.parent()?.to_path_buf()
    } else {
        start_path.to_path_buf()
    };

    loop {
        for config_name in PRETTIER_CONFIG_FILES {
            let config_path = current.join(config_name);
            if config_path.exists() {
                return Some(config_path);
            }
        }

        // Check package.json for prettier key
        let package_json = current.join("package.json");
        if package_json.exists() {
            if let Ok(content) = std::fs::read_to_string(&package_json) {
                if let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) {
                    if json.get("prettier").is_some() {
                        return Some(package_json);
                    }
                }
            }
        }

        if !current.pop() {
            break;
        }
    }

    None
}

/// Find .prettierignore file
fn find_prettier_ignore(start_path: &Path) -> Option<PathBuf> {
    let mut current = if start_path.is_file() {
        start_path.parent()?.to_path_buf()
    } else {
        start_path.to_path_buf()
    };

    loop {
        let ignore_path = current.join(".prettierignore");
        if ignore_path.exists() {
            return Some(ignore_path);
        }

        if !current.pop() {
            break;
        }
    }

    None
}

/// Format content using Prettier
async fn format_with_prettier(
    content: &str,
    file_path: &Path,
    working_dir: Option<&Path>,
    parser: Option<&str>,
    range: Option<&FormatRange>,
    options: Option<&FormatterOptions>,
) -> Result<FormatResult, String> {
    let ext = file_path.extension().and_then(|e| e.to_str()).unwrap_or("");

    let parser = parser
        .map(|p| p.to_string())
        .or_else(|| get_parser_for_extension(ext).map(|p| p.to_string()));

    let work_dir = working_dir.unwrap_or(Path::new("."));

    // Build prettier command arguments
    let mut args: Vec<String> = vec!["prettier".to_string(), "--stdin-filepath".to_string()];
    args.push(file_path.to_string_lossy().to_string());

    if let Some(p) = &parser {
        args.push("--parser".to_string());
        args.push(p.clone());
    }

    // Add range arguments if specified
    if let Some(r) = range {
        args.push("--range-start".to_string());
        args.push(format!("{}", r.start_line));
        args.push("--range-end".to_string());
        args.push(format!("{}", r.end_line));
    }

    // Add options
    if let Some(opts) = options {
        if let Some(tw) = opts.tab_width {
            args.push("--tab-width".to_string());
            args.push(tw.to_string());
        }
        if let Some(ut) = opts.use_tabs {
            if ut {
                args.push("--use-tabs".to_string());
            }
        }
        if let Some(pw) = opts.print_width {
            args.push("--print-width".to_string());
            args.push(pw.to_string());
        }
        if let Some(sq) = opts.single_quote {
            if sq {
                args.push("--single-quote".to_string());
            }
        }
        if let Some(ref tc) = opts.trailing_comma {
            args.push("--trailing-comma".to_string());
            args.push(tc.clone());
        }
        if let Some(bs) = opts.bracket_spacing {
            if !bs {
                args.push("--no-bracket-spacing".to_string());
            }
        }
        if let Some(semi) = opts.semi {
            if !semi {
                args.push("--no-semi".to_string());
            }
        }
        if let Some(ref eol) = opts.end_of_line {
            args.push("--end-of-line".to_string());
            args.push(eol.clone());
        }
    }

    debug!("Running prettier with args: {:?}", args);

    // Run prettier via npx
    let mut child = process_utils::async_command(if cfg!(windows) { "npx.cmd" } else { "npx" })
        .args(&args)
        .current_dir(work_dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to spawn prettier: {}", e))?;

    // Write content to stdin
    if let Some(stdin) = child.stdin.as_mut() {
        use tokio::io::AsyncWriteExt;
        stdin
            .write_all(content.as_bytes())
            .await
            .map_err(|e| format!("Failed to write to prettier stdin: {}", e))?;
    }

    let output = child
        .wait_with_output()
        .await
        .map_err(|e| format!("Failed to wait for prettier: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        error!("Prettier failed: {}", stderr);
        return Err(format!("Prettier failed: {}", stderr));
    }

    let formatted = String::from_utf8(output.stdout)
        .map_err(|e| format!("Invalid UTF-8 in prettier output: {}", e))?;

    let warnings: Vec<String> = if !output.stderr.is_empty() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        stderr
            .lines()
            .filter(|line| !line.is_empty())
            .map(|s| s.to_string())
            .collect()
    } else {
        vec![]
    };

    let changed = formatted != content;

    Ok(FormatResult {
        content: formatted,
        changed,
        formatter: FormatterType::Prettier,
        warnings,
    })
}

/// Format content using rustfmt
async fn format_with_rustfmt(content: &str, _file_path: &Path) -> Result<FormatResult, String> {
    let mut child = process_utils::async_command("rustfmt")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to spawn rustfmt: {}", e))?;

    if let Some(stdin) = child.stdin.as_mut() {
        use tokio::io::AsyncWriteExt;
        stdin
            .write_all(content.as_bytes())
            .await
            .map_err(|e| format!("Failed to write to rustfmt stdin: {}", e))?;
    }

    let output = child
        .wait_with_output()
        .await
        .map_err(|e| format!("Failed to wait for rustfmt: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("rustfmt failed: {}", stderr));
    }

    let formatted = String::from_utf8(output.stdout)
        .map_err(|e| format!("Invalid UTF-8 in rustfmt output: {}", e))?;

    let changed = formatted != content;

    Ok(FormatResult {
        content: formatted,
        changed,
        formatter: FormatterType::Rustfmt,
        warnings: vec![],
    })
}

/// Format content using black (Python)
async fn format_with_black(content: &str, _file_path: &Path) -> Result<FormatResult, String> {
    let mut child = process_utils::async_command("black")
        .args(["-", "--quiet"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to spawn black: {}", e))?;

    if let Some(stdin) = child.stdin.as_mut() {
        use tokio::io::AsyncWriteExt;
        stdin
            .write_all(content.as_bytes())
            .await
            .map_err(|e| format!("Failed to write to black stdin: {}", e))?;
    }

    let output = child
        .wait_with_output()
        .await
        .map_err(|e| format!("Failed to wait for black: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("black failed: {}", stderr));
    }

    let formatted = String::from_utf8(output.stdout)
        .map_err(|e| format!("Invalid UTF-8 in black output: {}", e))?;

    let changed = formatted != content;

    Ok(FormatResult {
        content: formatted,
        changed,
        formatter: FormatterType::Black,
        warnings: vec![],
    })
}

/// Format content using gofmt
async fn format_with_gofmt(content: &str, _file_path: &Path) -> Result<FormatResult, String> {
    let mut child = process_utils::async_command("gofmt")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to spawn gofmt: {}", e))?;

    if let Some(stdin) = child.stdin.as_mut() {
        use tokio::io::AsyncWriteExt;
        stdin
            .write_all(content.as_bytes())
            .await
            .map_err(|e| format!("Failed to write to gofmt stdin: {}", e))?;
    }

    let output = child
        .wait_with_output()
        .await
        .map_err(|e| format!("Failed to wait for gofmt: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("gofmt failed: {}", stderr));
    }

    let formatted = String::from_utf8(output.stdout)
        .map_err(|e| format!("Invalid UTF-8 in gofmt output: {}", e))?;

    let changed = formatted != content;

    Ok(FormatResult {
        content: formatted,
        changed,
        formatter: FormatterType::Gofmt,
        warnings: vec![],
    })
}

/// Format content using clang-format (C/C++/ObjC)
async fn format_with_clang_format(content: &str, file_path: &Path) -> Result<FormatResult, String> {
    let mut child = process_utils::async_command("clang-format")
        .args(["--style=file", "--fallback-style=LLVM", "--assume-filename"])
        .arg(file_path.to_string_lossy().to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to spawn clang-format (is it installed?): {}", e))?;

    if let Some(stdin) = child.stdin.as_mut() {
        use tokio::io::AsyncWriteExt;
        stdin
            .write_all(content.as_bytes())
            .await
            .map_err(|e| format!("Failed to write to clang-format stdin: {}", e))?;
    }

    let output = child
        .wait_with_output()
        .await
        .map_err(|e| format!("Failed to wait for clang-format: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("clang-format failed: {}", stderr));
    }

    let formatted = String::from_utf8(output.stdout)
        .map_err(|e| format!("Invalid UTF-8 in clang-format output: {}", e))?;

    let changed = formatted != content;

    Ok(FormatResult {
        content: formatted,
        changed,
        formatter: FormatterType::ClangFormat,
        warnings: vec![],
    })
}

/// Format content using Biome (JavaScript/TypeScript/JSON)
async fn format_with_biome(
    content: &str,
    file_path: &Path,
    working_dir: Option<&Path>,
) -> Result<FormatResult, String> {
    let work_dir = working_dir.unwrap_or(Path::new("."));

    let mut child = process_utils::async_command(if cfg!(windows) { "npx.cmd" } else { "npx" })
        .args([
            "@biomejs/biome",
            "format",
            "--stdin-file-path",
            &file_path.to_string_lossy(),
        ])
        .current_dir(work_dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to spawn biome (is it installed?): {}", e))?;

    if let Some(stdin) = child.stdin.as_mut() {
        use tokio::io::AsyncWriteExt;
        stdin
            .write_all(content.as_bytes())
            .await
            .map_err(|e| format!("Failed to write to biome stdin: {}", e))?;
    }

    let output = child
        .wait_with_output()
        .await
        .map_err(|e| format!("Failed to wait for biome: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("biome failed: {}", stderr));
    }

    let formatted = String::from_utf8(output.stdout)
        .map_err(|e| format!("Invalid UTF-8 in biome output: {}", e))?;

    let changed = formatted != content;

    Ok(FormatResult {
        content: formatted,
        changed,
        formatter: FormatterType::Biome,
        warnings: vec![],
    })
}

/// Format content using Deno (JavaScript/TypeScript/Markdown/JSON)
async fn format_with_deno(content: &str, file_path: &Path) -> Result<FormatResult, String> {
    let mut child = process_utils::async_command("deno")
        .args(["fmt", "-", "--ext"])
        .arg(
            file_path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("ts"),
        )
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to spawn deno (is it installed?): {}", e))?;

    if let Some(stdin) = child.stdin.as_mut() {
        use tokio::io::AsyncWriteExt;
        stdin
            .write_all(content.as_bytes())
            .await
            .map_err(|e| format!("Failed to write to deno stdin: {}", e))?;
    }

    let output = child
        .wait_with_output()
        .await
        .map_err(|e| format!("Failed to wait for deno: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("deno fmt failed: {}", stderr));
    }

    let formatted = String::from_utf8(output.stdout)
        .map_err(|e| format!("Invalid UTF-8 in deno output: {}", e))?;

    let changed = formatted != content;

    Ok(FormatResult {
        content: formatted,
        changed,
        formatter: FormatterType::Deno,
        warnings: vec![],
    })
}

// ==================== Tauri Commands ====================

/// Format content with the appropriate formatter
#[tauri::command]
pub async fn formatter_format(request: FormatRequest) -> Result<FormatResult, String> {
    info!("Format request for: {}", request.file_path);

    let file_path = Path::new(&request.file_path);
    let working_dir = request.working_directory.as_ref().map(|p| Path::new(p));

    let ext = file_path.extension().and_then(|e| e.to_str()).unwrap_or("");

    // Determine formatter based on file extension
    let formatter_type = match ext.to_lowercase().as_str() {
        "rs" => FormatterType::Rustfmt,
        "py" | "pyw" | "pyi" => FormatterType::Black,
        "go" => FormatterType::Gofmt,
        "c" | "h" | "cpp" | "cc" | "cxx" | "hpp" | "hxx" | "m" | "mm" => FormatterType::ClangFormat,
        _ => FormatterType::Prettier,
    };

    match formatter_type {
        FormatterType::Prettier => {
            format_with_prettier(
                &request.content,
                file_path,
                working_dir,
                request.parser.as_deref(),
                request.range.as_ref(),
                request.options.as_ref(),
            )
            .await
        }
        FormatterType::Rustfmt => format_with_rustfmt(&request.content, file_path).await,
        FormatterType::Black => format_with_black(&request.content, file_path).await,
        FormatterType::Gofmt => format_with_gofmt(&request.content, file_path).await,
        FormatterType::ClangFormat => format_with_clang_format(&request.content, file_path).await,
        FormatterType::Biome => format_with_biome(&request.content, file_path, working_dir).await,
        FormatterType::Deno => format_with_deno(&request.content, file_path).await,
    }
}

/// Format content using a specific formatter
#[tauri::command]
pub async fn formatter_format_with(
    request: FormatRequest,
    formatter: FormatterType,
) -> Result<FormatResult, String> {
    info!(
        "Format request for: {} with {:?}",
        request.file_path, formatter
    );

    let file_path = Path::new(&request.file_path);
    let working_dir = request.working_directory.as_ref().map(|p| Path::new(p));

    match formatter {
        FormatterType::Prettier => {
            format_with_prettier(
                &request.content,
                file_path,
                working_dir,
                request.parser.as_deref(),
                request.range.as_ref(),
                request.options.as_ref(),
            )
            .await
        }
        FormatterType::Rustfmt => format_with_rustfmt(&request.content, file_path).await,
        FormatterType::Black => format_with_black(&request.content, file_path).await,
        FormatterType::Gofmt => format_with_gofmt(&request.content, file_path).await,
        FormatterType::ClangFormat => format_with_clang_format(&request.content, file_path).await,
        FormatterType::Biome => format_with_biome(&request.content, file_path, working_dir).await,
        FormatterType::Deno => format_with_deno(&request.content, file_path).await,
    }
}

/// Detect formatter configuration for a file
#[tauri::command]
pub async fn formatter_detect_config(
    file_path: String,
    working_directory: Option<String>,
) -> Result<ConfigInfo, String> {
    let path = Path::new(&file_path);
    let work_dir = working_directory.as_ref().map(|p| Path::new(p));

    // Check prettier availability
    let (prettier_available, prettier_version, _) = check_prettier_available(work_dir).await;

    // Find prettier config
    let config_path = find_prettier_config(path).map(|p| p.to_string_lossy().to_string());

    // Find prettier ignore
    let ignore_path = find_prettier_ignore(path);
    let has_ignore_file = ignore_path.is_some();
    let ignore_path_str = ignore_path.map(|p| p.to_string_lossy().to_string());

    // Get available formatters for this file type
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");

    let language = match ext.to_lowercase().as_str() {
        "ts" | "tsx" | "mts" | "cts" => "typescript",
        "js" | "jsx" | "mjs" | "cjs" => "javascript",
        "rs" => "rust",
        "py" | "pyw" | "pyi" => "python",
        "go" => "go",
        "c" | "h" => "c",
        "cpp" | "cc" | "cxx" | "hpp" => "cpp",
        "json" | "jsonc" => "json",
        "html" | "htm" => "html",
        "css" => "css",
        "scss" => "scss",
        "less" => "less",
        "md" | "mdx" => "markdown",
        "yaml" | "yml" => "yaml",
        _ => "unknown",
    };

    let available_formatters = get_formatters_for_language(language);

    Ok(ConfigInfo {
        config_path,
        prettier_available,
        prettier_version,
        available_formatters,
        has_ignore_file,
        ignore_path: ignore_path_str,
    })
}

/// Check which formatters are available
#[tauri::command]
pub async fn formatter_check_available(
    working_directory: Option<String>,
) -> Result<Vec<FormatterInfo>, String> {
    let work_dir = working_directory.as_ref().map(|p| Path::new(p));
    let mut results = Vec::new();

    // Check Prettier
    let (prettier_avail, prettier_ver, prettier_path) = check_prettier_available(work_dir).await;
    results.push(FormatterInfo {
        formatter: FormatterType::Prettier,
        available: prettier_avail,
        version: prettier_ver,
        path: prettier_path,
    });

    // Check rustfmt
    let rustfmt_result = process_utils::async_command("rustfmt")
        .arg("--version")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .await;

    if let Ok(output) = rustfmt_result {
        if output.status.success() {
            let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
            results.push(FormatterInfo {
                formatter: FormatterType::Rustfmt,
                available: true,
                version: Some(version),
                path: Some("rustfmt".to_string()),
            });
        } else {
            results.push(FormatterInfo {
                formatter: FormatterType::Rustfmt,
                available: false,
                version: None,
                path: None,
            });
        }
    } else {
        results.push(FormatterInfo {
            formatter: FormatterType::Rustfmt,
            available: false,
            version: None,
            path: None,
        });
    }

    // Check black
    let black_result = process_utils::async_command("black")
        .arg("--version")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .await;

    if let Ok(output) = black_result {
        if output.status.success() {
            let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
            results.push(FormatterInfo {
                formatter: FormatterType::Black,
                available: true,
                version: Some(version),
                path: Some("black".to_string()),
            });
        } else {
            results.push(FormatterInfo {
                formatter: FormatterType::Black,
                available: false,
                version: None,
                path: None,
            });
        }
    } else {
        results.push(FormatterInfo {
            formatter: FormatterType::Black,
            available: false,
            version: None,
            path: None,
        });
    }

    // Check gofmt
    let gofmt_result = process_utils::async_command("gofmt")
        .arg("-h") // gofmt doesn't have --version, use -h
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .await;

    let gofmt_available = gofmt_result.is_ok();
    results.push(FormatterInfo {
        formatter: FormatterType::Gofmt,
        available: gofmt_available,
        version: None, // gofmt doesn't report version
        path: if gofmt_available {
            Some("gofmt".to_string())
        } else {
            None
        },
    });

    // Check biome
    let biome_result = process_utils::async_command(if cfg!(windows) { "npx.cmd" } else { "npx" })
        .args(["@biomejs/biome", "--version"])
        .current_dir(work_dir.unwrap_or(Path::new(".")))
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .await;

    if let Ok(output) = biome_result {
        if output.status.success() {
            let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
            results.push(FormatterInfo {
                formatter: FormatterType::Biome,
                available: true,
                version: Some(version),
                path: Some("npx @biomejs/biome".to_string()),
            });
        } else {
            results.push(FormatterInfo {
                formatter: FormatterType::Biome,
                available: false,
                version: None,
                path: None,
            });
        }
    } else {
        results.push(FormatterInfo {
            formatter: FormatterType::Biome,
            available: false,
            version: None,
            path: None,
        });
    }

    // Check clang-format
    let clang_format_result = process_utils::async_command("clang-format")
        .arg("--version")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .await;

    if let Ok(output) = clang_format_result {
        if output.status.success() {
            let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
            results.push(FormatterInfo {
                formatter: FormatterType::ClangFormat,
                available: true,
                version: Some(version),
                path: Some("clang-format".to_string()),
            });
        } else {
            results.push(FormatterInfo {
                formatter: FormatterType::ClangFormat,
                available: false,
                version: None,
                path: None,
            });
        }
    } else {
        results.push(FormatterInfo {
            formatter: FormatterType::ClangFormat,
            available: false,
            version: None,
            path: None,
        });
    }

    // Check deno
    let deno_result = process_utils::async_command("deno")
        .arg("--version")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .await;

    if let Ok(output) = deno_result {
        if output.status.success() {
            let version = String::from_utf8_lossy(&output.stdout)
                .lines()
                .next()
                .unwrap_or("")
                .trim()
                .to_string();
            results.push(FormatterInfo {
                formatter: FormatterType::Deno,
                available: true,
                version: Some(version),
                path: Some("deno".to_string()),
            });
        } else {
            results.push(FormatterInfo {
                formatter: FormatterType::Deno,
                available: false,
                version: None,
                path: None,
            });
        }
    } else {
        results.push(FormatterInfo {
            formatter: FormatterType::Deno,
            available: false,
            version: None,
            path: None,
        });
    }

    Ok(results)
}

/// Get the parser for a file extension
#[tauri::command]
pub fn formatter_get_parser(file_path: String) -> Option<String> {
    let path = Path::new(&file_path);
    let ext = path.extension().and_then(|e| e.to_str())?;
    get_parser_for_extension(ext).map(|s| s.to_string())
}
