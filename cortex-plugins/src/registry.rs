//! Plugin registry for managing loaded plugins.

use crate::{Plugin, PluginCapability, PluginError, PluginInfo, PluginTool, Result};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{info, warn};

/// Registry for loaded plugins.
pub struct PluginRegistry {
    /// Loaded plugins.
    #[allow(clippy::type_complexity)]
    plugins: RwLock<HashMap<String, Arc<RwLock<Box<dyn Plugin>>>>>,
}

impl PluginRegistry {
    pub fn new() -> Self {
        Self {
            plugins: RwLock::new(HashMap::new()),
        }
    }

    /// Register a plugin.
    pub async fn register(&self, plugin: Box<dyn Plugin>) -> Result<()> {
        let info = plugin.info().clone();
        let id = info.id.clone();

        self.plugins
            .write()
            .await
            .insert(id.clone(), Arc::new(RwLock::new(plugin)));

        info!("Registered plugin: {} v{}", info.name, info.version);
        Ok(())
    }

    /// Unregister a plugin.
    pub async fn unregister(&self, id: &str) -> Result<()> {
        if let Some(plugin) = self.plugins.write().await.remove(id) {
            let mut plugin = plugin.write().await;
            plugin.shutdown().await?;
            info!("Unregistered plugin: {}", id);
        }
        Ok(())
    }

    /// Get a plugin by ID.
    pub async fn get(&self, id: &str) -> Option<Arc<RwLock<Box<dyn Plugin>>>> {
        self.plugins.read().await.get(id).cloned()
    }

    /// List all plugins.
    pub async fn list(&self) -> Vec<PluginInfo> {
        let plugins = self.plugins.read().await;
        let mut infos = Vec::new();

        for plugin in plugins.values() {
            let plugin = plugin.read().await;
            infos.push(plugin.info().clone());
        }

        infos
    }

    /// List plugins with a specific capability.
    pub async fn list_with_capability(&self, cap: PluginCapability) -> Vec<PluginInfo> {
        self.list()
            .await
            .into_iter()
            .filter(|p| p.has_capability(cap))
            .collect()
    }

    /// Get all tools from all plugins.
    pub async fn all_tools(&self) -> Vec<(String, PluginTool)> {
        let plugins = self.plugins.read().await;
        let mut tools = Vec::new();

        for (id, plugin) in plugins.iter() {
            let plugin = plugin.read().await;
            for tool in plugin.tools() {
                tools.push((id.clone(), tool));
            }
        }

        tools
    }

    /// Execute a tool from a plugin.
    pub async fn execute_tool(
        &self,
        plugin_id: &str,
        tool_name: &str,
        args: serde_json::Value,
        ctx: &crate::PluginContext,
    ) -> Result<serde_json::Value> {
        let plugins = self.plugins.read().await;
        let plugin = plugins
            .get(plugin_id)
            .ok_or_else(|| PluginError::NotFound(plugin_id.to_string()))?;

        let plugin = plugin.read().await;
        plugin.execute_tool(tool_name, args, ctx).await
    }

    /// Initialize all plugins.
    pub async fn init_all(&self) -> Result<()> {
        let plugins = self.plugins.read().await;

        for (id, plugin) in plugins.iter() {
            let mut plugin = plugin.write().await;
            if let Err(e) = plugin.init().await {
                warn!("Failed to initialize plugin {}: {}", id, e);
            }
        }

        Ok(())
    }

    /// Shutdown all plugins.
    pub async fn shutdown_all(&self) -> Result<()> {
        let plugins = self.plugins.read().await;

        for (id, plugin) in plugins.iter() {
            let mut plugin = plugin.write().await;
            if let Err(e) = plugin.shutdown().await {
                warn!("Failed to shutdown plugin {}: {}", id, e);
            }
        }

        Ok(())
    }

    /// Check if a plugin is registered.
    pub async fn is_registered(&self, id: &str) -> bool {
        self.plugins.read().await.contains_key(id)
    }

    /// Get plugin count.
    pub async fn count(&self) -> usize {
        self.plugins.read().await.len()
    }
}

impl Default for PluginRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin::SimplePlugin;

    #[tokio::test]
    async fn test_plugin_registry() {
        let registry = PluginRegistry::new();

        let info = PluginInfo::new("test", "Test Plugin", "1.0.0");
        let plugin = SimplePlugin::new(info);

        registry.register(Box::new(plugin)).await.unwrap();

        assert!(registry.is_registered("test").await);
        assert_eq!(registry.count().await, 1);

        let plugins = registry.list().await;
        assert_eq!(plugins.len(), 1);
        assert_eq!(plugins[0].id, "test");
    }
}
