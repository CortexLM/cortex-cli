//! Language Server Protocol integration for Cortex.
//!
//! This module provides LSP support for Cortex, enabling features like:
//! - AI-powered code completions
//! - Inline suggestions
//! - Code actions
//! - Diagnostics

use zed_extension_api::{self as zed, LanguageServerId, Result, Worktree, settings::LspSettings};

use crate::CortexExtension;

/// The Cortex LSP server name.
pub const SERVER_NAME: &str = "Cortex-lsp";

/// Get the language server command.
pub fn language_server_command(
    extension: &mut CortexExtension,
    language_server_id: &LanguageServerId,
    _worktree: &Worktree,
) -> Result<zed::Command> {
    if language_server_id.as_ref() != SERVER_NAME {
        return Err(format!("Unknown language server: {}", language_server_id));
    }

    // Find the Cortex binary
    let binary = extension.find_Cortex_binary()?;

    Ok(zed::Command {
        command: binary,
        args: vec!["lsp".to_string(), "start".to_string()],
        env: build_env_vars(extension),
    })
}

/// Get initialization options for the language server.
pub fn initialization_options(
    extension: &CortexExtension,
    language_server_id: &LanguageServerId,
    worktree: &Worktree,
) -> Result<Option<zed::serde_json::Value>> {
    if language_server_id.as_ref() != SERVER_NAME {
        return Ok(None);
    }

    // Get any user-configured settings
    let user_settings = LspSettings::for_worktree(SERVER_NAME, worktree)
        .ok()
        .and_then(|s| s.initialization_options);

    // Merge with default options
    let default_options = zed::serde_json::json!({
        "Cortex": {
            "apiEndpoint": extension.config.api_endpoint,
            "defaultModel": extension.config.default_model,
            "features": {
                "completions": true,
                "inlineHints": true,
                "codeActions": true,
                "diagnostics": true
            },
            "completion": {
                "triggerCharacters": [".", ":", "(", "{", "[", "\"", "'", "/"],
                "debounceMs": 150,
                "maxSuggestions": 10
            },
            "inline": {
                "enabled": true,
                "debounceMs": 500
            }
        }
    });

    // If user has custom settings, merge them
    if let Some(user) = user_settings {
        let merged = merge_json(default_options, user);
        Ok(Some(merged))
    } else {
        Ok(Some(default_options))
    }
}

/// Get workspace configuration for the language server.
pub fn workspace_configuration(
    extension: &CortexExtension,
    language_server_id: &LanguageServerId,
    worktree: &Worktree,
) -> Result<Option<zed::serde_json::Value>> {
    if language_server_id.as_ref() != SERVER_NAME {
        return Ok(None);
    }

    // Get user-configured workspace settings
    let user_settings = LspSettings::for_worktree(SERVER_NAME, worktree)
        .ok()
        .and_then(|s| s.settings);

    let workspace_path = worktree.root_path();

    let default_config = zed::serde_json::json!({
        "Cortex": {
            "workspace": {
                "root": workspace_path,
                "excludePatterns": [
                    "**/node_modules/**",
                    "**/target/**",
                    "**/.git/**",
                    "**/dist/**",
                    "**/build/**"
                ]
            },
            "ai": {
                "model": extension.config.default_model,
                "temperature": 0.1,
                "maxTokens": 2048
            },
            "indexing": {
                "enabled": true,
                "languages": ["rust", "typescript", "python", "go", "javascript"],
                "maxFileSize": 1048576
            }
        }
    });

    if let Some(user) = user_settings {
        let merged = merge_json(default_config, user);
        Ok(Some(merged))
    } else {
        Ok(Some(default_config))
    }
}

/// Build environment variables for the LSP server.
fn build_env_vars(extension: &CortexExtension) -> zed::EnvVars {
    let mut env = zed::EnvVars::default();

    // Set the API endpoint
    env.insert(
        "Cortex_API_ENDPOINT".to_string(),
        extension.config.api_endpoint.clone(),
    );

    // Set auth token if available
    if let Some(token) = &extension.config.auth_token {
        env.insert("Cortex_AUTH_TOKEN".to_string(), token.clone());
    }

    // Set the default model
    env.insert(
        "Cortex_DEFAULT_MODEL".to_string(),
        extension.config.default_model.clone(),
    );

    env
}

/// Merge two JSON values, with the second overriding the first.
fn merge_json(
    base: zed::serde_json::Value,
    override_val: zed::serde_json::Value,
) -> zed::serde_json::Value {
    match (base, override_val) {
        (
            zed::serde_json::Value::Object(mut base_map),
            zed::serde_json::Value::Object(override_map),
        ) => {
            for (key, value) in override_map {
                let merged = if let Some(base_value) = base_map.remove(&key) {
                    merge_json(base_value, value)
                } else {
                    value
                };
                base_map.insert(key, merged);
            }
            zed::serde_json::Value::Object(base_map)
        }
        (_, override_val) => override_val,
    }
}

/// LSP capabilities supported by Cortex.
#[derive(Debug, Clone)]
pub struct CortexLspCapabilities {
    /// Code completion support.
    pub completions: bool,
    /// Inline hint support.
    pub inline_hints: bool,
    /// Code action support.
    pub code_actions: bool,
    /// Diagnostic support.
    pub diagnostics: bool,
    /// Semantic tokens support.
    pub semantic_tokens: bool,
    /// Document formatting support.
    pub formatting: bool,
}

impl Default for CortexLspCapabilities {
    fn default() -> Self {
        Self {
            completions: true,
            inline_hints: true,
            code_actions: true,
            diagnostics: true,
            semantic_tokens: false,
            formatting: false,
        }
    }
}

/// Completion trigger characters.
pub const COMPLETION_TRIGGERS: &[char] = &['.', ':', '(', '{', '[', '"', '\'', '/'];

/// Code action kinds supported.
pub mod code_action_kinds {
    pub const QUICKFIX: &str = "quickfix";
    pub const REFACTOR: &str = "refactor";
    pub const REFACTOR_EXTRACT: &str = "refactor.extract";
    pub const REFACTOR_INLINE: &str = "refactor.inline";
    pub const REFACTOR_REWRITE: &str = "refactor.rewrite";
    pub const SOURCE: &str = "source";
    pub const SOURCE_ORGANIZE_IMPORTS: &str = "source.organizeImports";
}

/// Diagnostic severity levels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticSeverity {
    Error = 1,
    Warning = 2,
    Information = 3,
    Hint = 4,
}

/// A diagnostic message from Cortex.
#[derive(Debug, Clone)]
pub struct CortexDiagnostic {
    /// The diagnostic message.
    pub message: String,
    /// The severity level.
    pub severity: DiagnosticSeverity,
    /// Source of the diagnostic.
    pub source: String,
    /// Diagnostic code.
    pub code: Option<String>,
    /// Related information.
    pub related_info: Vec<String>,
}

impl CortexDiagnostic {
    /// Create a new diagnostic.
    pub fn new(message: impl Into<String>, severity: DiagnosticSeverity) -> Self {
        Self {
            message: message.into(),
            severity,
            source: "Cortex".to_string(),
            code: None,
            related_info: Vec::new(),
        }
    }

    /// Set the diagnostic code.
    pub fn with_code(mut self, code: impl Into<String>) -> Self {
        self.code = Some(code.into());
        self
    }

    /// Add related information.
    pub fn with_related(mut self, info: impl Into<String>) -> Self {
        self.related_info.push(info.into());
        self
    }
}
