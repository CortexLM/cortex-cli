//! MCP Server Installer
//!
//! Handles the installation and configuration of MCP servers from the registry.

use super::data::{InstallMethod, McpServerEntry};
use anyhow::{Context, Result, anyhow};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::PathBuf;
use tokio::fs;

// ============================================================================
// Installer Configuration
// ============================================================================

/// Configuration for the MCP installer.
#[derive(Debug, Clone)]
pub struct InstallerConfig {
    /// Path to the MCP configuration file.
    pub config_path: PathBuf,
    /// Whether to validate environment variables before installation.
    pub validate_env: bool,
    /// Whether to backup the config file before modifying.
    pub backup_config: bool,
}

impl InstallerConfig {
    /// Create a new installer config with the default MCP config path.
    pub fn new() -> Self {
        Self::with_path(Self::default_config_path())
    }

    /// Create a new installer config with a custom path.
    pub fn with_path(config_path: PathBuf) -> Self {
        Self {
            config_path,
            validate_env: true,
            backup_config: true,
        }
    }

    /// Get the default MCP configuration path.
    pub fn default_config_path() -> PathBuf {
        // Try common locations
        if let Some(config_dir) = dirs::config_dir() {
            // ~/.config/cortex/mcp.json on Linux/macOS
            config_dir.join("cortex").join("mcp.json")
        } else if let Some(home) = dirs::home_dir() {
            // Fallback to ~/.cortex/mcp.json
            home.join(".cortex").join("mcp.json")
        } else {
            // Last resort
            PathBuf::from("mcp.json")
        }
    }

    /// Disable environment variable validation.
    pub fn skip_env_validation(mut self) -> Self {
        self.validate_env = false;
        self
    }

    /// Disable config backup.
    pub fn skip_backup(mut self) -> Self {
        self.backup_config = false;
        self
    }
}

impl Default for InstallerConfig {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// MCP Installer
// ============================================================================

/// Installer for MCP servers from the registry.
#[derive(Debug)]
pub struct McpInstaller {
    /// Installer configuration.
    config: InstallerConfig,
}

impl McpInstaller {
    /// Create a new installer with default configuration.
    pub fn new() -> Self {
        Self {
            config: InstallerConfig::default(),
        }
    }

    /// Create a new installer with custom configuration.
    pub fn with_config(config: InstallerConfig) -> Self {
        Self { config }
    }

    /// Install an MCP server from a registry entry.
    ///
    /// This adds the server configuration to the MCP config file.
    pub async fn install(&self, entry: &McpServerEntry) -> Result<InstallResult> {
        // Validate environment variables if enabled
        if self.config.validate_env {
            self.validate_env(entry)?;
        }

        // Generate the server configuration
        let server_config = self.generate_config(entry)?;

        // Add to the MCP config file
        self.add_to_config(&entry.id, server_config).await?;

        Ok(InstallResult {
            server_id: entry.id.clone(),
            server_name: entry.name.clone(),
            config_path: self.config.config_path.clone(),
            missing_env: self.check_missing_env(entry),
        })
    }

    /// Uninstall an MCP server by ID.
    pub async fn uninstall(&self, server_id: &str) -> Result<()> {
        let mut mcp_config = self.load_mcp_config().await?;

        if let Some(servers) = mcp_config.get_mut("mcpServers") {
            if let Some(obj) = servers.as_object_mut() {
                if obj.remove(server_id).is_none() {
                    return Err(anyhow!("Server '{}' not found in configuration", server_id));
                }
            }
        }

        self.save_mcp_config(&mcp_config).await?;
        Ok(())
    }

    /// Check if a server is installed.
    pub async fn is_installed(&self, server_id: &str) -> Result<bool> {
        let mcp_config = self.load_mcp_config().await?;

        if let Some(servers) = mcp_config.get("mcpServers") {
            if let Some(obj) = servers.as_object() {
                return Ok(obj.contains_key(server_id));
            }
        }

        Ok(false)
    }

    /// Get list of installed server IDs.
    pub async fn installed_servers(&self) -> Result<Vec<String>> {
        let mcp_config = self.load_mcp_config().await?;

        if let Some(servers) = mcp_config.get("mcpServers") {
            if let Some(obj) = servers.as_object() {
                return Ok(obj.keys().cloned().collect());
            }
        }

        Ok(Vec::new())
    }

    /// Validate that all required environment variables are set.
    fn validate_env(&self, entry: &McpServerEntry) -> Result<()> {
        let missing: Vec<&String> = entry
            .required_env
            .iter()
            .filter(|env| std::env::var(env).is_err())
            .collect();

        if !missing.is_empty() {
            let missing_list: Vec<&str> = missing.iter().map(|s| s.as_str()).collect();
            return Err(anyhow!(
                "Missing required environment variables for '{}': {}.\n\
                 Please set these before installing:\n{}",
                entry.name,
                missing_list.join(", "),
                missing
                    .iter()
                    .map(|e| format!("  export {}=<value>", e))
                    .collect::<Vec<_>>()
                    .join("\n")
            ));
        }

        Ok(())
    }

    /// Check which environment variables are missing (without failing).
    fn check_missing_env(&self, entry: &McpServerEntry) -> Vec<String> {
        entry
            .required_env
            .iter()
            .filter(|env| std::env::var(env).is_err())
            .cloned()
            .collect()
    }

    /// Generate the MCP server configuration.
    fn generate_config(&self, entry: &McpServerEntry) -> Result<Value> {
        let mut config = match &entry.install {
            InstallMethod::Npx { package } => {
                json!({
                    "command": "npx",
                    "args": ["-y", package]
                })
            }
            InstallMethod::Pip { package } => {
                json!({
                    "command": "python",
                    "args": ["-m", package]
                })
            }
            InstallMethod::Docker { image } => {
                json!({
                    "command": "docker",
                    "args": ["run", "-i", "--rm", image]
                })
            }
            InstallMethod::Uvx { package } => {
                json!({
                    "command": "uvx",
                    "args": [package]
                })
            }
            InstallMethod::Binary { url } => {
                // For binary downloads, we'd need to download and install
                // For now, return a placeholder config
                json!({
                    "command": "binary",
                    "args": [],
                    "_note": format!("Binary should be downloaded from: {}", url)
                })
            }
            InstallMethod::Custom { command, args } => {
                json!({
                    "command": command,
                    "args": args
                })
            }
        };

        // Add config template if present
        if let Some(ref template) = entry.config_template {
            config["config"] = template.clone();
        }

        // Add environment variable references
        if !entry.required_env.is_empty() {
            let mut env = serde_json::Map::new();
            for var in &entry.required_env {
                env.insert(var.clone(), json!(format!("${{{}}}", var)));
            }
            config["env"] = Value::Object(env);
        }

        Ok(config)
    }

    /// Load the MCP configuration file.
    async fn load_mcp_config(&self) -> Result<Value> {
        if self.config.config_path.exists() {
            let content = fs::read_to_string(&self.config.config_path)
                .await
                .context("Failed to read MCP config file")?;

            serde_json::from_str(&content).context("Failed to parse MCP config file")
        } else {
            // Return default empty config
            Ok(json!({
                "mcpServers": {}
            }))
        }
    }

    /// Save the MCP configuration file.
    async fn save_mcp_config(&self, config: &Value) -> Result<()> {
        // Create parent directories if needed
        if let Some(parent) = self.config.config_path.parent() {
            fs::create_dir_all(parent)
                .await
                .context("Failed to create config directory")?;
        }

        // Backup existing config if enabled
        if self.config.backup_config && self.config.config_path.exists() {
            let backup_path = self.config.config_path.with_extension("json.bak");
            fs::copy(&self.config.config_path, &backup_path)
                .await
                .context("Failed to backup config file")?;
        }

        // Write the new config
        let content = serde_json::to_string_pretty(config)?;
        fs::write(&self.config.config_path, content)
            .await
            .context("Failed to write MCP config file")?;

        Ok(())
    }

    /// Add a server configuration to the MCP config file.
    async fn add_to_config(&self, id: &str, server_config: Value) -> Result<()> {
        let mut mcp_config = self.load_mcp_config().await?;

        // Ensure mcpServers object exists
        if !mcp_config.get("mcpServers").is_some() {
            mcp_config["mcpServers"] = json!({});
        }

        // Add the server
        mcp_config["mcpServers"][id] = server_config;

        self.save_mcp_config(&mcp_config).await?;
        Ok(())
    }

    /// Update a server configuration.
    pub async fn update_config(
        &self,
        server_id: &str,
        updates: HashMap<String, Value>,
    ) -> Result<()> {
        let mut mcp_config = self.load_mcp_config().await?;

        if let Some(servers) = mcp_config.get_mut("mcpServers") {
            if let Some(server) = servers.get_mut(server_id) {
                if let Some(obj) = server.as_object_mut() {
                    for (key, value) in updates {
                        obj.insert(key, value);
                    }
                }
            } else {
                return Err(anyhow!("Server '{}' not found", server_id));
            }
        }

        self.save_mcp_config(&mcp_config).await?;
        Ok(())
    }

    /// Get the configuration path.
    pub fn config_path(&self) -> &PathBuf {
        &self.config.config_path
    }
}

impl Default for McpInstaller {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Install Result
// ============================================================================

/// Result of an MCP server installation.
#[derive(Debug, Clone)]
pub struct InstallResult {
    /// The installed server's ID.
    pub server_id: String,
    /// The installed server's name.
    pub server_name: String,
    /// Path to the configuration file.
    pub config_path: PathBuf,
    /// Environment variables that are not currently set.
    pub missing_env: Vec<String>,
}

impl InstallResult {
    /// Check if there are missing environment variables.
    pub fn has_missing_env(&self) -> bool {
        !self.missing_env.is_empty()
    }

    /// Get a user-friendly message about the installation.
    pub fn message(&self) -> String {
        let mut lines = vec![format!(
            "✓ Installed MCP server '{}' ({})",
            self.server_name, self.server_id
        )];

        lines.push(format!(
            "  Configuration saved to: {}",
            self.config_path.display()
        ));

        if !self.missing_env.is_empty() {
            lines.push(String::new());
            lines.push("⚠ Warning: The following environment variables are not set:".to_string());
            for env in &self.missing_env {
                lines.push(format!("    - {}", env));
            }
            lines.push(String::new());
            lines.push(
                "  The server may not work correctly until these are configured.".to_string(),
            );
        }

        lines.join("\n")
    }
}

// ============================================================================
// Installation Preview
// ============================================================================

/// Preview of what will be installed.
#[derive(Debug, Clone)]
pub struct InstallPreview {
    /// Server entry being installed.
    pub entry: McpServerEntry,
    /// Generated configuration.
    pub config: Value,
    /// Missing environment variables.
    pub missing_env: Vec<String>,
    /// Configuration file path.
    pub config_path: PathBuf,
}

impl McpInstaller {
    /// Preview an installation without making changes.
    pub fn preview(&self, entry: &McpServerEntry) -> Result<InstallPreview> {
        let config = self.generate_config(entry)?;
        let missing_env = self.check_missing_env(entry);

        Ok(InstallPreview {
            entry: entry.clone(),
            config,
            missing_env,
            config_path: self.config.config_path.clone(),
        })
    }
}

impl InstallPreview {
    /// Format as a readable preview.
    pub fn format(&self) -> String {
        let mut lines = Vec::new();

        lines.push(format!("Server: {} ({})", self.entry.name, self.entry.id));
        lines.push(format!("Category: {}", self.entry.category));
        lines.push(format!("Install method: {}", self.entry.install_command()));
        lines.push(String::new());

        lines.push("Configuration to be added:".to_string());
        if let Ok(pretty) = serde_json::to_string_pretty(&self.config) {
            for line in pretty.lines() {
                lines.push(format!("  {}", line));
            }
        }

        lines.push(String::new());
        lines.push(format!("Config file: {}", self.config_path.display()));

        if !self.missing_env.is_empty() {
            lines.push(String::new());
            lines.push("⚠ Missing environment variables:".to_string());
            for env in &self.missing_env {
                lines.push(format!("  - {}", env));
            }
        }

        lines.join("\n")
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn test_entry() -> McpServerEntry {
        McpServerEntry {
            id: "test-server".to_string(),
            name: "Test Server".to_string(),
            description: "A test MCP server".to_string(),
            category: crate::registry::McpCategory::Development,
            install: InstallMethod::Npx {
                package: "@test/mcp-server".to_string(),
            },
            config_template: Some(json!({ "option": true })),
            required_env: vec!["TEST_API_KEY".to_string()],
            homepage: None,
            icon: None,
            tags: vec![],
        }
    }

    #[test]
    fn test_generate_config_npx() {
        let installer = McpInstaller::new();
        let entry = test_entry();
        let config = installer.generate_config(&entry).unwrap();

        assert_eq!(config["command"], "npx");
        assert_eq!(config["args"][0], "-y");
        assert_eq!(config["args"][1], "@test/mcp-server");
        assert!(config["config"]["option"].as_bool().unwrap());
    }

    #[test]
    fn test_generate_config_docker() {
        let installer = McpInstaller::new();
        let entry = McpServerEntry {
            id: "docker-test".to_string(),
            name: "Docker Test".to_string(),
            description: "Test".to_string(),
            category: crate::registry::McpCategory::Development,
            install: InstallMethod::Docker {
                image: "test/image:latest".to_string(),
            },
            config_template: None,
            required_env: vec![],
            homepage: None,
            icon: None,
            tags: vec![],
        };

        let config = installer.generate_config(&entry).unwrap();
        assert_eq!(config["command"], "docker");
        assert_eq!(config["args"][0], "run");
        assert_eq!(config["args"][3], "test/image:latest");
    }

    #[tokio::test]
    async fn test_install_preview() {
        let installer = McpInstaller::new();
        let entry = test_entry();
        let preview = installer.preview(&entry).unwrap();

        assert_eq!(preview.entry.id, "test-server");
        assert!(!preview.missing_env.is_empty());
    }

    #[tokio::test]
    async fn test_install_uninstall() {
        let dir = tempdir().unwrap();
        let config_path = dir.path().join("mcp.json");

        let installer = McpInstaller::with_config(
            InstallerConfig::with_path(config_path.clone()).skip_env_validation(),
        );

        let entry = test_entry();

        // Install
        let result = installer.install(&entry).await.unwrap();
        assert_eq!(result.server_id, "test-server");
        assert!(config_path.exists());

        // Check installed
        assert!(installer.is_installed("test-server").await.unwrap());

        // Uninstall
        installer.uninstall("test-server").await.unwrap();
        assert!(!installer.is_installed("test-server").await.unwrap());
    }

    #[tokio::test]
    async fn test_installed_servers() {
        let dir = tempdir().unwrap();
        let config_path = dir.path().join("mcp.json");

        let installer = McpInstaller::with_config(
            InstallerConfig::with_path(config_path).skip_env_validation(),
        );

        // Initially empty
        let servers = installer.installed_servers().await.unwrap();
        assert!(servers.is_empty());

        // Install a server
        let entry = test_entry();
        installer.install(&entry).await.unwrap();

        // Now has one server
        let servers = installer.installed_servers().await.unwrap();
        assert_eq!(servers.len(), 1);
        assert!(servers.contains(&"test-server".to_string()));
    }

    #[test]
    fn test_install_result_message() {
        let result = InstallResult {
            server_id: "test".to_string(),
            server_name: "Test Server".to_string(),
            config_path: PathBuf::from("/config/mcp.json"),
            missing_env: vec!["API_KEY".to_string()],
        };

        let msg = result.message();
        assert!(msg.contains("Test Server"));
        assert!(msg.contains("API_KEY"));
        assert!(msg.contains("Warning"));
    }
}
