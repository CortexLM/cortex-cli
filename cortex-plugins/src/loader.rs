//! Plugin loader for loading plugins from files/directories.

use crate::{Plugin, PluginError, PluginInfo, Result};
use std::path::{Path, PathBuf};
use tracing::{debug, info};

/// Plugin loader for discovering and loading plugins.
pub struct PluginLoader {
    /// Search paths for plugins.
    search_paths: Vec<PathBuf>,
}

impl PluginLoader {
    pub fn new() -> Self {
        Self {
            search_paths: Vec::new(),
        }
    }

    /// Add a search path.
    pub fn add_search_path(&mut self, path: impl Into<PathBuf>) {
        self.search_paths.push(path.into());
    }

    /// Add default search paths.
    pub fn with_defaults(mut self) -> Self {
        // Global plugins
        if let Some(home) = dirs::home_dir() {
            self.search_paths.push(home.join(".config/fabric/plugins"));
            self.search_paths.push(home.join(".fabric/plugins"));
        }

        // Local plugins
        self.search_paths.push(PathBuf::from(".fabric/plugins"));

        self
    }

    /// Discover plugins in search paths.
    pub async fn discover(&self) -> Vec<DiscoveredPlugin> {
        let mut plugins = Vec::new();

        for search_path in &self.search_paths {
            if !search_path.exists() {
                continue;
            }

            debug!("Searching for plugins in: {:?}", search_path);

            // Look for plugin manifests
            if let Ok(mut entries) = tokio::fs::read_dir(search_path).await {
                while let Ok(Some(entry)) = entries.next_entry().await {
                    let path = entry.path();

                    // Check for plugin.json manifest
                    let manifest_path = if path.is_dir() {
                        path.join("plugin.json")
                    } else if path.extension().map(|e| e == "json").unwrap_or(false) {
                        path.clone()
                    } else {
                        continue;
                    };

                    if manifest_path.exists() {
                        if let Some(plugin) = self.load_manifest(&manifest_path).await {
                            plugins.push(plugin);
                        }
                    }
                }
            }
        }

        info!("Discovered {} plugins", plugins.len());
        plugins
    }

    /// Load a plugin manifest.
    async fn load_manifest(&self, path: &Path) -> Option<DiscoveredPlugin> {
        let content = tokio::fs::read_to_string(path).await.ok()?;
        let manifest: PluginManifest = serde_json::from_str(&content).ok()?;

        Some(DiscoveredPlugin {
            manifest,
            path: path.parent().unwrap_or(path).to_path_buf(),
        })
    }

    /// Load a specific plugin by path.
    pub async fn load(&self, path: &Path) -> Result<Box<dyn Plugin>> {
        let manifest_path = if path.is_dir() {
            path.join("plugin.json")
        } else {
            path.to_path_buf()
        };

        let content = tokio::fs::read_to_string(&manifest_path)
            .await
            .map_err(|e| PluginError::LoadError(e.to_string()))?;

        let manifest: PluginManifest =
            serde_json::from_str(&content).map_err(|e| PluginError::LoadError(e.to_string()))?;

        // Create plugin instance
        let info = PluginInfo::new(&manifest.id, &manifest.name, &manifest.version)
            .with_description(manifest.description.unwrap_or_default());

        let plugin = crate::plugin::SimplePlugin::new(info);

        info!("Loaded plugin: {} v{}", manifest.name, manifest.version);
        Ok(Box::new(plugin))
    }
}

impl Default for PluginLoader {
    fn default() -> Self {
        Self::new()
    }
}

/// Plugin manifest file format.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct PluginManifest {
    /// Plugin ID.
    pub id: String,
    /// Plugin name.
    pub name: String,
    /// Version.
    pub version: String,
    /// Description.
    pub description: Option<String>,
    /// Author.
    pub author: Option<String>,
    /// Entry point (for script plugins).
    pub main: Option<String>,
    /// Tools provided.
    #[serde(default)]
    pub tools: Vec<ToolManifest>,
    /// Hooks provided.
    #[serde(default)]
    pub hooks: Vec<HookManifest>,
}

/// Tool manifest.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct ToolManifest {
    pub name: String,
    pub description: String,
    pub parameters: serde_json::Value,
}

/// Hook manifest.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct HookManifest {
    pub hook_type: String,
    pub pattern: Option<String>,
    pub command: Vec<String>,
}

/// A discovered plugin.
#[derive(Debug, Clone)]
pub struct DiscoveredPlugin {
    pub manifest: PluginManifest,
    pub path: PathBuf,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_plugin_loader() {
        let loader = PluginLoader::new().with_defaults();
        let plugins = loader.discover().await;
        // May be empty if no plugins installed - just verify it completes without panic
        let _ = plugins.len();
    }
}
