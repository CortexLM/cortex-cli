//! Utility functions for agent management.
//!
//! Contains helper functions used across the agent command module.

use anyhow::{bail, Result};

/// Validate a model name for agent creation.
///
/// Returns the validated model name, resolving aliases if needed.
/// Checks that the model is in valid format (provider/model or known alias).
pub fn validate_model_name(model: &str) -> Result<String> {
    use cortex_common::resolve_model_alias;

    // First, resolve any alias (e.g., "sonnet" -> "anthropic/claude-sonnet-4-20250514")
    let resolved = resolve_model_alias(model);

    // Check if model is in provider/model format or just model name
    // Valid formats:
    // - "provider/model" (e.g., "anthropic/claude-sonnet-4-20250514")
    // - Known model name (e.g., "gpt-4o", "claude-sonnet-4-20250514")
    // - Known alias (e.g., "sonnet", "opus")

    // If the model contains a '/', it should be in provider/model format
    if resolved.contains('/') {
        let parts: Vec<&str> = resolved.splitn(2, '/').collect();
        if parts.len() != 2 || parts[0].is_empty() || parts[1].is_empty() {
            bail!(
                "Invalid model format: '{}'. Expected 'provider/model' format.\n\
                 Examples: anthropic/claude-sonnet-4-20250514, openai/gpt-4o\n\
                 Run 'cortex models list' to see available models.",
                model
            );
        }
        // Validate provider is a known provider
        let valid_providers = [
            "anthropic",
            "openai",
            "google",
            "mistral",
            "xai",
            "deepseek",
            "ollama",
        ];
        let provider = parts[0].to_lowercase();
        if !valid_providers.contains(&provider.as_str()) {
            eprintln!(
                "Warning: Unknown provider '{}'. Known providers: {}",
                provider,
                valid_providers.join(", ")
            );
        }
    } else {
        // Model name without provider - check if it looks valid
        // Model names typically contain alphanumeric chars, hyphens, dots, and colons
        let valid_chars = resolved
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' || c == ':');
        if !valid_chars || resolved.is_empty() {
            bail!(
                "Invalid model name: '{}'. Model names should contain only alphanumeric characters, hyphens, underscores, dots, and colons.\n\
                 Run 'cortex models list' to see available models.",
                model
            );
        }
    }

    Ok(resolved.to_string())
}

/// Simple glob pattern matching for --filter flag.
pub fn matches_pattern(name: &str, pattern: &str) -> bool {
    let pattern = pattern.to_lowercase();
    let name = name.to_lowercase();

    // Handle simple glob patterns
    if pattern.starts_with('*') && pattern.ends_with('*') {
        // *pattern* - contains
        let inner = &pattern[1..pattern.len() - 1];
        name.contains(inner)
    } else if pattern.starts_with('*') {
        // *pattern - ends with
        name.ends_with(&pattern[1..])
    } else if pattern.ends_with('*') {
        // pattern* - starts with
        name.starts_with(&pattern[..pattern.len() - 1])
    } else {
        // exact match
        name == pattern
    }
}

/// Format a hex color as an ANSI-colored preview block.
///
/// Converts a hex color like "#FF5733" to an ANSI escape sequence that
/// displays a colored block (using true color if supported).
pub fn format_color_preview(hex_color: &str) -> String {
    // Parse hex color (strip leading # if present)
    let hex = hex_color.trim_start_matches('#');

    // Only process valid 6-character hex colors
    if hex.len() != 6 {
        return String::new();
    }

    // Parse RGB components
    let r = u8::from_str_radix(&hex[0..2], 16).unwrap_or(128);
    let g = u8::from_str_radix(&hex[2..4], 16).unwrap_or(128);
    let b = u8::from_str_radix(&hex[4..6], 16).unwrap_or(128);

    // Create ANSI true color (24-bit) escape sequence for background
    // Format: \x1b[48;2;R;G;Bm (background color)
    // Use 2 space characters as the "block" with reset at end
    format!("\x1b[48;2;{};{};{}m  \x1b[0m", r, g, b)
}

/// Reserved command names that cannot be used as agent names.
pub const RESERVED_NAMES: &[&str] = &[
    "help",
    "version",
    "run",
    "exec",
    "login",
    "logout",
    "mcp",
    "agent",
    "resume",
    "sessions",
    "export",
    "import",
    "config",
    "serve",
    "models",
    "upgrade",
    "uninstall",
    "stats",
    "github",
    "pr",
    "scrape",
    "acp",
    "debug",
    "servers",
    "sandbox",
    "completion",
    "features",
];

/// Available tools for agent configuration.
pub const AVAILABLE_TOOLS: &[&str] = &[
    "Read",
    "Create",
    "Edit",
    "MultiEdit",
    "LS",
    "Grep",
    "Glob",
    "Execute",
    "FetchUrl",
    "WebSearch",
    "TodoWrite",
    "TodoRead",
    "Task",
    "ApplyPatch",
    "CodeSearch",
    "ViewImage",
    "LspDiagnostics",
    "LspHover",
    "LspSymbols",
];
