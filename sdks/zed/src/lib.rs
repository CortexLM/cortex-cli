//! Fabric Zed Extension
//!
//! This extension integrates Cortex CLI with the Zed editor, providing:
//! - Slash commands for AI interactions (/fabric, /ask, /explain, etc.)
//! - Context server for code context
//! - Language server integration
//! - Assistant panel integration

mod context;
mod cortex_lsp;
mod slash_commands;

use zed_extension_api::{self as zed, Result};

/// Main extension struct that coordinates all Fabric features.
pub struct FabricExtension {
    /// Cached path to the Cortex CLI binary.
    fabric_binary_path: Option<String>,
    /// Configuration for the extension.
    config: FabricConfig,
}

/// Configuration for the Fabric extension.
#[derive(Debug, Clone, Default)]
pub struct FabricConfig {
    /// API endpoint for Fabric backend.
    pub api_endpoint: String,
    /// Authentication token.
    pub auth_token: Option<String>,
    /// Default model to use.
    pub default_model: String,
    /// Whether to stream responses.
    pub stream_responses: bool,
}

impl FabricExtension {
    /// Find the Cortex CLI binary path.
    fn find_fabric_binary(&mut self) -> Result<String> {
        if let Some(path) = &self.fabric_binary_path {
            return Ok(path.clone());
        }

        // Try to find fabric in common locations
        let (platform, _arch) = zed::current_platform();

        let binary_name = match platform {
            zed::Os::Windows => "fabric.exe",
            _ => "Cortex",
        };

        // Check if fabric is in PATH by trying to run it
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
                self.fabric_binary_path = Some(path.clone());
                return Ok(path);
            }
        }

        // Fallback to just using the binary name (assumes it's in PATH)
        self.fabric_binary_path = Some(binary_name.to_string());
        Ok(binary_name.to_string())
    }

    /// Execute a Cortex CLI command and return the output.
    fn execute_fabric_command(&mut self, args: &[&str]) -> Result<String> {
        let binary = self.find_fabric_binary()?;

        let mut command = zed_extension_api::process::Command::new(&binary);
        for arg in args {
            command = command.arg(*arg);
        }

        let output = command
            .output()
            .map_err(|e| format!("Failed to execute fabric command: {}", e))?;

        if !output.status.success {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Fabric command failed: {}", stderr));
        }

        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }
}

impl zed::Extension for FabricExtension {
    fn new() -> Self {
        Self {
            fabric_binary_path: None,
            config: FabricConfig {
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

zed::register_extension!(FabricExtension);
