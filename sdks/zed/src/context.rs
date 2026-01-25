//! Context server integration for Cortex.
//!
//! This module provides a context server that enables Cortex to understand
//! the current code context, project structure, and relevant files.

use zed_extension_api::{
    self as zed, ContextServerConfiguration, ContextServerId, Project, Result,
};

use crate::CortexExtension;

/// The Cortex context server name.
pub const SERVER_NAME: &str = "Cortex-context";

/// Get the context server command.
pub fn server_command(
    extension: &mut CortexExtension,
    context_server_id: &ContextServerId,
    project: &Project,
) -> Result<zed::Command> {
    if context_server_id.as_ref() != SERVER_NAME {
        return Err(format!("Unknown context server: {}", context_server_id));
    }

    // Find the Cortex binary
    let binary = extension.find_Cortex_binary()?;

    // Get worktree IDs from project
    let worktree_ids = project.worktree_ids();

    let mut args = vec!["context-server".to_string(), "start".to_string()];

    // Add worktree IDs as arguments (the Cortex CLI will resolve them)
    for id in &worktree_ids {
        args.push("--worktree-id".to_string());
        args.push(id.to_string());
    }

    Ok(zed::Command {
        command: binary,
        args,
        env: build_env_vars(extension),
    })
}

/// Get the context server configuration.
pub fn server_configuration(
    extension: &CortexExtension,
    context_server_id: &ContextServerId,
    project: &Project,
) -> Result<Option<ContextServerConfiguration>> {
    if context_server_id.as_ref() != SERVER_NAME {
        return Ok(None);
    }

    // Build the settings JSON
    let worktree_ids = project.worktree_ids();
    let worktrees: Vec<_> = worktree_ids
        .iter()
        .map(|id| {
            zed::serde_json::json!({
                "id": id
            })
        })
        .collect();

    let default_settings = zed::serde_json::json!({
        "Cortex": {
            "apiEndpoint": extension.config.api_endpoint,
            "defaultModel": extension.config.default_model
        },
        "context": {
            "worktrees": worktrees,
            "indexing": {
                "enabled": true,
                "languages": get_supported_languages(),
                "maxFileSize": 1048576,
                "excludePatterns": get_default_exclude_patterns()
            },
            "embedding": {
                "enabled": true,
                "model": "text-embedding-3-small",
                "chunkSize": 512,
                "overlap": 50
            }
        },
        "mcp": {
            "version": "0.1.0",
            "capabilities": {
                "resources": true,
                "tools": true,
                "prompts": true
            }
        }
    });

    let settings_schema = zed::serde_json::json!({
        "$schema": "http://json-schema.org/draft-07/schema#",
        "type": "object",
        "properties": {
            "Cortex": {
                "type": "object",
                "properties": {
                    "apiEndpoint": {
                        "type": "string",
                        "description": "The Cortex API endpoint URL"
                    },
                    "defaultModel": {
                        "type": "string",
                        "description": "Default AI model to use"
                    }
                }
            },
            "context": {
                "type": "object",
                "properties": {
                    "indexing": {
                        "type": "object",
                        "properties": {
                            "enabled": { "type": "boolean" },
                            "languages": { "type": "array", "items": { "type": "string" } },
                            "maxFileSize": { "type": "integer" }
                        }
                    }
                }
            }
        }
    });

    let installation_instructions = r#"
# Cortex Context Server Setup

## Prerequisites

1. **Cortex CLI**: Install the Cortex CLI from [cortex.dev](https://cortex.dev)
   ```bash
   curl -fsSL https://cortex.dev/install.sh | sh
   ```

2. **API Configuration**: Set your Cortex API endpoint and authentication:
   ```bash
   Cortex config set api.endpoint http://localhost:3000
   Cortex auth login
   ```

## Configuration

The context server can be configured through Zed's settings. Add the following to your settings.json:

```json
{
  "context_servers": {
    "Cortex-context": {
      "settings": {
        "Cortex": {
          "apiEndpoint": "http://localhost:3000",
          "defaultModel": "gpt-4"
        },
        "context": {
          "indexing": {
            "enabled": true,
            "languages": ["rust", "typescript", "python"]
          }
        }
      }
    }
  }
}
```

## Verification

To verify the context server is working:

1. Open a project in Zed
2. Open the Assistant panel (Cmd+Shift+A / Ctrl+Shift+A)
3. You should see the Cortex context server listed in available contexts
"#;

    Ok(Some(ContextServerConfiguration {
        installation_instructions: installation_instructions.to_string(),
        settings_schema: settings_schema.to_string(),
        default_settings: default_settings.to_string(),
    }))
}

/// Build environment variables for the context server.
fn build_env_vars(extension: &CortexExtension) -> zed::EnvVars {
    let mut env = zed::EnvVars::default();

    env.insert(
        "Cortex_API_ENDPOINT".to_string(),
        extension.config.api_endpoint.clone(),
    );

    if let Some(token) = &extension.config.auth_token {
        env.insert("Cortex_AUTH_TOKEN".to_string(), token.clone());
    }

    env.insert(
        "Cortex_DEFAULT_MODEL".to_string(),
        extension.config.default_model.clone(),
    );

    // Enable MCP protocol
    env.insert("cortex_mcp_ENABLED".to_string(), "true".to_string());

    env
}

/// Get the list of supported languages for indexing.
fn get_supported_languages() -> Vec<&'static str> {
    vec![
        "rust",
        "typescript",
        "javascript",
        "python",
        "go",
        "java",
        "c",
        "cpp",
        "csharp",
        "ruby",
        "php",
        "swift",
        "kotlin",
        "scala",
        "elixir",
        "haskell",
        "ocaml",
        "lua",
        "zig",
        "markdown",
        "json",
        "yaml",
        "toml",
    ]
}

/// Get the default exclude patterns.
fn get_default_exclude_patterns() -> Vec<&'static str> {
    vec![
        "**/node_modules/**",
        "**/target/**",
        "**/.git/**",
        "**/dist/**",
        "**/build/**",
        "**/__pycache__/**",
        "**/.venv/**",
        "**/vendor/**",
        "**/*.min.js",
        "**/*.min.css",
        "**/package-lock.json",
        "**/yarn.lock",
        "**/Cargo.lock",
        "**/.next/**",
        "**/.nuxt/**",
    ]
}

/// Context types that can be provided.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContextType {
    /// Current file content.
    CurrentFile,
    /// Selected code.
    Selection,
    /// Entire project structure.
    Project,
    /// Git history and changes.
    Git,
    /// Related files (imports, dependencies).
    RelatedFiles,
    /// Symbol definitions.
    Symbols,
    /// Documentation.
    Documentation,
}

/// A context item provided to Cortex.
#[derive(Debug, Clone)]
pub struct ContextItem {
    /// The type of context.
    pub context_type: ContextType,
    /// The content.
    pub content: String,
    /// Optional file path.
    pub file_path: Option<String>,
    /// Optional line range.
    pub line_range: Option<(u32, u32)>,
    /// Relevance score (0.0 - 1.0).
    pub relevance: f32,
}

impl ContextItem {
    /// Create a new context item.
    pub fn new(context_type: ContextType, content: String) -> Self {
        Self {
            context_type,
            content,
            file_path: None,
            line_range: None,
            relevance: 1.0,
        }
    }

    /// Set the file path.
    pub fn with_file_path(mut self, path: impl Into<String>) -> Self {
        self.file_path = Some(path.into());
        self
    }

    /// Set the line range.
    pub fn with_line_range(mut self, start: u32, end: u32) -> Self {
        self.line_range = Some((start, end));
        self
    }

    /// Set the relevance score.
    pub fn with_relevance(mut self, relevance: f32) -> Self {
        self.relevance = relevance.clamp(0.0, 1.0);
        self
    }
}

/// MCP (Model Context Protocol) resource types.
pub mod mcp {
    /// Resource URI schemes.
    pub mod schemes {
        pub const FILE: &str = "file";
        pub const Cortex: &str = "Cortex";
        pub const GIT: &str = "git";
        pub const SYMBOL: &str = "symbol";
    }

    /// Tool identifiers.
    pub mod tools {
        pub const READ_FILE: &str = "Cortex_read_file";
        pub const SEARCH_CODE: &str = "Cortex_search_code";
        pub const GET_SYMBOLS: &str = "Cortex_get_symbols";
        pub const GET_REFERENCES: &str = "Cortex_get_references";
        pub const GET_DIAGNOSTICS: &str = "Cortex_get_diagnostics";
        pub const EXECUTE_COMMAND: &str = "Cortex_execute_command";
    }

    /// Prompt templates.
    pub mod prompts {
        pub const EXPLAIN_CODE: &str = "Cortex_explain_code";
        pub const REVIEW_CODE: &str = "cortex_review_code";
        pub const GENERATE_TESTS: &str = "Cortex_generate_tests";
        pub const REFACTOR_CODE: &str = "Cortex_refactor_code";
        pub const DOCUMENT_CODE: &str = "Cortex_document_code";
    }
}

/// Context aggregator for collecting and ranking context items.
pub struct ContextAggregator {
    items: Vec<ContextItem>,
    max_tokens: usize,
}

impl ContextAggregator {
    /// Create a new aggregator with a token limit.
    pub fn new(max_tokens: usize) -> Self {
        Self {
            items: Vec::new(),
            max_tokens,
        }
    }

    /// Add a context item.
    pub fn add(&mut self, item: ContextItem) {
        self.items.push(item);
    }

    /// Get the aggregated context, sorted by relevance.
    pub fn aggregate(&mut self) -> Vec<&ContextItem> {
        // Sort by relevance (highest first)
        self.items.sort_by(|a, b| {
            b.relevance
                .partial_cmp(&a.relevance)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        // Estimate tokens and truncate if needed
        let mut total_tokens = 0;
        let mut result = Vec::new();

        for item in &self.items {
            let item_tokens = estimate_tokens(&item.content);
            if total_tokens + item_tokens <= self.max_tokens {
                total_tokens += item_tokens;
                result.push(item);
            }
        }

        result
    }

    /// Clear all items.
    pub fn clear(&mut self) {
        self.items.clear();
    }
}

/// Estimate the number of tokens in a string.
fn estimate_tokens(text: &str) -> usize {
    // Rough estimate: ~4 characters per token
    text.len() / 4
}
