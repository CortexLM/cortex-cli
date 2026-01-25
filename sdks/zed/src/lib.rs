//! Cortex Zed Extension
//!
//! This extension integrates Cortex CLI with the Zed editor, providing:
//! - Slash commands for AI interactions (/Cortex, /ask, /explain, etc.)
//! - Context server for code context
//! - Language server integration
//! - Assistant panel integration

mod context;
mod cortex_lsp;
mod slash_commands;

use zed_extension_api::{self as zed, Result};

/// Main extension struct that coordinates all Cortex features.
pub struct CortexExtension {
    /// Cached path to the Cortex CLI binary.
    Cortex_binary_path: Option<String>,
    /// Configuration for the extension.
    config: CortexConfig,
}

/// Configuration for the Cortex extension.
#[derive(Debug, Clone, Default)]
pub struct CortexConfig {
    /// API endpoint for Cortex backend.
    pub api_endpoint: String,
    /// Authentication token.
    pub auth_token: Option<String>,
    /// Default model to use.
    pub default_model: String,
    /// Whether to stream responses.
    pub stream_responses: bool,
}

impl CortexExtension {
    /// Find the Cortex CLI binary path.
    fn find_Cortex_binary(&mut self) -> Result<String> {
        if let Some(path) = &self.Cortex_binary_path {
            return Ok(path.clone());
        }

        // Try to find Cortex in common locations
        let (platform, _arch) = zed::current_platform();

        let binary_name = match platform {
            zed::Os::Windows => "Cortex.exe",
            _ => "Cortex",
        };

        // Check if Cortex is in PATH by trying to run it
        let check_command = match platform {
            zed::Os::Windows => {
                zed_extension_api::process::Command::new("where").arg(binary_name)
            }
            _ => zed_extension_api::process::Command::new("which").arg(binary_name),
        };

        if let Ok(output) = check_command.output() {
            let path = String::from_utf8_lossy(&output.stdout)
                .trim()
                .lines()
                .next()
                .unwrap_or("")
                .to_string();

            if !path.is_empty() {
                self.Cortex_binary_path = Some(path.clone());
                return Ok(path);
            }
        }

        // Fallback to just using the binary name (assumes it's in PATH)
        self.Cortex_binary_path = Some(binary_name.to_string());
        Ok(binary_name.to_string())
    }

    /// Execute a Cortex CLI command and return the output.
    fn execute_Cortex_command(&mut self, args: &[&str]) -> Result<String> {
        let binary = self.find_Cortex_binary()?;

        let mut command = zed_extension_api::process::Command::new(&binary);
        for arg in args {
            command = command.arg(*arg);
        }

        let output = command
            .output()
            .map_err(|e| format!("Failed to execute Cortex command: {}", e))?;

        if !output.status.success {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Cortex command failed: {}", stderr));
        }

        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }
}

impl zed::Extension for CortexExtension {
    fn new() -> Self {
        Self {
            Cortex_binary_path: None,
            config: CortexConfig {
                api_endpoint: "http://localhost:3000".to_string(),
                auth_token: None,
                default_model: "gpt-4".to_string(),
                stream_responses: true,
            },
        }
    }

    fn language_server_command(
        &mut self,
        language_server_id: &zed::LanguageServerId,
        worktree: &zed::Worktree,
    ) -> Result<zed::Command> {
        cortex_lsp::language_server_command(self, language_server_id, worktree)
    }

    fn language_server_initialization_options(
        &mut self,
        language_server_id: &zed::LanguageServerId,
        worktree: &zed::Worktree,
    ) -> Result<Option<zed::serde_json::Value>> {
        cortex_lsp::initialization_options(self, language_server_id, worktree)
    }

    fn language_server_workspace_configuration(
        &mut self,
        language_server_id: &zed::LanguageServerId,
        worktree: &zed::Worktree,
    ) -> Result<Option<zed::serde_json::Value>> {
        cortex_lsp::workspace_configuration(self, language_server_id, worktree)
    }

    fn complete_slash_command_argument(
        &self,
        command: zed::SlashCommand,
        args: Vec<String>,
    ) -> Result<Vec<zed::SlashCommandArgumentCompletion>, String> {
        slash_commands::complete_argument(&command, &args)
    }

    fn run_slash_command(
        &self,
        command: zed::SlashCommand,
        args: Vec<String>,
        worktree: Option<&zed::Worktree>,
    ) -> Result<zed::SlashCommandOutput, String> {
        slash_commands::run_command(self, &command, &args, worktree)
    }

    fn context_server_command(
        &mut self,
        context_server_id: &zed::ContextServerId,
        project: &zed::Project,
    ) -> Result<zed::Command> {
        context::server_command(self, context_server_id, project)
    }

    fn context_server_configuration(
        &mut self,
        context_server_id: &zed::ContextServerId,
        project: &zed::Project,
    ) -> Result<Option<zed::ContextServerConfiguration>> {
        context::server_configuration(self, context_server_id, project)
    }
}

zed::register_extension!(CortexExtension);
