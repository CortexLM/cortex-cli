//! Plugin definitions and types.

use serde::{Deserialize, Serialize};

/// Plugin capabilities.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginCapability {
    /// Provides custom tools.
    Tools,
    /// Provides hooks.
    Hooks,
    /// Provides formatters.
    Formatters,
    /// Provides custom commands.
    Commands,
    /// Provides custom agents.
    Agents,
}

/// Plugin information.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginInfo {
    /// Plugin identifier.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Version string.
    pub version: String,
    /// Description.
    pub description: Option<String>,
    /// Author.
    pub author: Option<String>,
    /// Homepage/repository URL.
    pub homepage: Option<String>,
    /// Capabilities provided by this plugin.
    pub capabilities: Vec<PluginCapability>,
    /// Plugin dependencies.
    pub dependencies: Vec<String>,
    /// Whether plugin is enabled.
    pub enabled: bool,
}

impl PluginInfo {
    pub fn new(id: impl Into<String>, name: impl Into<String>, version: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            version: version.into(),
            description: None,
            author: None,
            homepage: None,
            capabilities: Vec::new(),
            dependencies: Vec::new(),
            enabled: true,
        }
    }

    pub fn with_description(mut self, desc: impl Into<String>) -> Self {
        self.description = Some(desc.into());
        self
    }

    pub fn with_author(mut self, author: impl Into<String>) -> Self {
        self.author = Some(author.into());
        self
    }

    pub fn with_capability(mut self, cap: PluginCapability) -> Self {
        self.capabilities.push(cap);
        self
    }

    pub fn with_capabilities(mut self, caps: Vec<PluginCapability>) -> Self {
        self.capabilities = caps;
        self
    }

    pub fn has_capability(&self, cap: PluginCapability) -> bool {
        self.capabilities.contains(&cap)
    }
}

/// A tool provided by a plugin.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginTool {
    /// Tool name.
    pub name: String,
    /// Tool description.
    pub description: String,
    /// JSON schema for parameters.
    pub parameters: serde_json::Value,
}

/// A hook provided by a plugin.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginHook {
    /// Hook type.
    pub hook_type: String,
    /// File pattern (for file hooks).
    pub pattern: Option<String>,
}

/// Plugin trait for implementing custom plugins.
#[async_trait::async_trait]
pub trait Plugin: Send + Sync {
    /// Get plugin information.
    fn info(&self) -> &PluginInfo;

    /// Initialize the plugin.
    async fn init(&mut self) -> crate::Result<()> {
        Ok(())
    }

    /// Shutdown the plugin.
    async fn shutdown(&mut self) -> crate::Result<()> {
        Ok(())
    }

    /// Get tools provided by this plugin.
    fn tools(&self) -> Vec<PluginTool> {
        Vec::new()
    }

    /// Execute a tool.
    async fn execute_tool(
        &self,
        name: &str,
        _args: serde_json::Value,
        _ctx: &crate::PluginContext,
    ) -> crate::Result<serde_json::Value> {
        Err(crate::PluginError::NotFound(name.to_string()))
    }

    /// Get hooks provided by this plugin.
    fn hooks(&self) -> Vec<PluginHook> {
        Vec::new()
    }
}

/// A simple plugin implementation.
pub struct SimplePlugin {
    info: PluginInfo,
    tools: Vec<PluginTool>,
}

impl SimplePlugin {
    pub fn new(info: PluginInfo) -> Self {
        Self {
            info,
            tools: Vec::new(),
        }
    }

    pub fn add_tool(mut self, tool: PluginTool) -> Self {
        self.tools.push(tool);
        self
    }
}

#[async_trait::async_trait]
impl Plugin for SimplePlugin {
    fn info(&self) -> &PluginInfo {
        &self.info
    }

    fn tools(&self) -> Vec<PluginTool> {
        self.tools.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_plugin_info() {
        let info = PluginInfo::new("test-plugin", "Test Plugin", "1.0.0")
            .with_description("A test plugin")
            .with_capability(PluginCapability::Tools);

        assert_eq!(info.id, "test-plugin");
        assert!(info.has_capability(PluginCapability::Tools));
        assert!(!info.has_capability(PluginCapability::Hooks));
    }
}
