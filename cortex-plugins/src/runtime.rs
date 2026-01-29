//! WASM runtime for executing plugins.
//!
//! This module provides the WebAssembly runtime using wasmtime
//! for executing plugin code in a sandboxed environment.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::RwLock;
use wasmtime::*;

use crate::api::{PluginContext, PluginHostFunctions};
use crate::manifest::PluginManifest;
use crate::plugin::{Plugin, PluginInfo, PluginState};
use crate::{PluginError, Result};

/// WASM runtime for executing plugins.
pub struct WasmRuntime {
    engine: Engine,
}

impl WasmRuntime {
    /// Create a new WASM runtime.
    pub fn new() -> Result<Self> {
        let mut config = Config::new();
        config.async_support(true);

        let engine = Engine::new(&config)?;

        Ok(Self { engine })
    }

    /// Compile a WASM module from bytes.
    pub fn compile(&self, wasm_bytes: &[u8]) -> Result<Module> {
        Module::new(&self.engine, wasm_bytes)
            .map_err(|e| PluginError::compilation_error("unknown", e.to_string()))
    }

    /// Compile a WASM module from a file.
    pub fn compile_file(&self, path: &Path) -> Result<Module> {
        Module::from_file(&self.engine, path)
            .map_err(|e| PluginError::compilation_error(path.display().to_string(), e.to_string()))
    }

    /// Get the engine reference.
    pub fn engine(&self) -> &Engine {
        &self.engine
    }
}

impl Default for WasmRuntime {
    fn default() -> Self {
        Self::new().expect("Failed to create WASM runtime")
    }
}

/// A WASM-based plugin implementation.
pub struct WasmPlugin {
    info: PluginInfo,
    manifest: PluginManifest,
    state: PluginState,
    wasm_path: PathBuf,
    module: Option<Module>,
    #[allow(dead_code)]
    host: Arc<PluginHostFunctions>,
    config: RwLock<HashMap<String, serde_json::Value>>,
    runtime: Arc<WasmRuntime>,
}

impl WasmPlugin {
    /// Create a new WASM plugin.
    pub fn new(manifest: PluginManifest, path: PathBuf, runtime: Arc<WasmRuntime>) -> Result<Self> {
        let info = PluginInfo::from_manifest(&manifest, path.clone());
        let wasm_path = path.join(crate::WASM_FILE);

        let host = Arc::new(PluginHostFunctions::new(&info.id, path.clone()));

        Ok(Self {
            info,
            manifest,
            state: PluginState::Discovered,
            wasm_path,
            module: None,
            host,
            config: RwLock::new(HashMap::new()),
            runtime,
        })
    }

    /// Load and compile the WASM module.
    pub fn load(&mut self) -> Result<()> {
        self.state = PluginState::Loading;

        if !self.wasm_path.exists() {
            self.state = PluginState::Error;
            return Err(PluginError::load_error(
                &self.info.id,
                format!("WASM file not found: {}", self.wasm_path.display()),
            ));
        }

        match self.runtime.compile_file(&self.wasm_path) {
            Ok(module) => {
                self.module = Some(module);
                self.state = PluginState::Loaded;
                tracing::info!(
                    "Loaded WASM plugin: {} v{}",
                    self.info.name,
                    self.info.version
                );
                Ok(())
            }
            Err(e) => {
                self.state = PluginState::Error;
                Err(e)
            }
        }
    }

    /// Call a WASM function with no arguments.
    pub async fn call_function(&self, name: &str) -> Result<i32> {
        let module = self
            .module
            .as_ref()
            .ok_or_else(|| PluginError::execution_error(&self.info.id, "Plugin not loaded"))?;

        let mut store = Store::new(self.runtime.engine(), ());
        let instance = Instance::new(&mut store, module, &[])
            .map_err(|e| PluginError::execution_error(&self.info.id, e.to_string()))?;

        let func = instance
            .get_typed_func::<(), i32>(&mut store, name)
            .map_err(|e| {
                PluginError::execution_error(
                    &self.info.id,
                    format!("Function '{}' not found or wrong signature: {}", name, e),
                )
            })?;

        func.call(&mut store, ())
            .map_err(|e| PluginError::execution_error(&self.info.id, e.to_string()))
    }
}

#[async_trait::async_trait]
impl Plugin for WasmPlugin {
    fn info(&self) -> &PluginInfo {
        &self.info
    }

    fn manifest(&self) -> &PluginManifest {
        &self.manifest
    }

    fn state(&self) -> PluginState {
        self.state
    }

    async fn init(&mut self) -> Result<()> {
        if self.state != PluginState::Loaded {
            return Err(PluginError::InvalidState {
                expected: "loaded".to_string(),
                actual: self.state.to_string(),
            });
        }

        self.state = PluginState::Initializing;

        // Call the plugin's init function if it exists
        if let Ok(result) = self.call_function("init").await {
            tracing::debug!(
                "Called init function for plugin {}: {}",
                self.info.id,
                result
            );
        }

        self.state = PluginState::Active;
        Ok(())
    }

    async fn shutdown(&mut self) -> Result<()> {
        self.state = PluginState::Unloading;

        // Call the plugin's shutdown function if it exists
        if let Ok(result) = self.call_function("shutdown").await {
            tracing::debug!(
                "Called shutdown function for plugin {}: {}",
                self.info.id,
                result
            );
        }

        self.state = PluginState::Unloaded;
        Ok(())
    }

    async fn execute_command(
        &self,
        name: &str,
        _args: Vec<String>,
        _ctx: &PluginContext,
    ) -> Result<String> {
        // Find the command in the manifest
        let cmd = self
            .manifest
            .commands
            .iter()
            .find(|c| c.name == name || c.aliases.contains(&name.to_string()))
            .ok_or_else(|| PluginError::CommandError(format!("Command '{}' not found", name)))?;

        // Determine the function name to call
        let func_name = format!("cmd_{}", cmd.name.replace('-', "_"));

        // Call the function
        let result = self.call_function(&func_name).await?;

        Ok(format!("Command {} executed with result: {}", name, result))
    }

    fn get_config(&self, key: &str) -> Option<serde_json::Value> {
        let config = self.config.blocking_read();
        config.get(key).cloned()
    }

    fn set_config(&mut self, key: &str, value: serde_json::Value) -> Result<()> {
        let mut config = self.config.blocking_write();
        config.insert(key.to_string(), value);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_wasm_runtime_creation() {
        let runtime = WasmRuntime::new();
        assert!(runtime.is_ok());
    }
}
