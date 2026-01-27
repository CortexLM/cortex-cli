//! Cortex Desktop Extension System
//!
//! This module provides the extension management system for Cortex Desktop,
//! including loading, installing, enabling/disabling, and managing extensions.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager};
use tracing::{error, info, warn};

/// Extension manifest schema - defines the structure of extension.json
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtensionManifest {
    /// Unique identifier for the extension
    pub name: String,
    /// Semantic version string
    pub version: String,
    /// Human-readable description
    pub description: String,
    /// Extension author
    pub author: String,
    /// Main entry point (JavaScript file for frontend extensions)
    #[serde(default)]
    pub main: Option<String>,
    /// Extension contributions
    #[serde(default)]
    pub contributes: ExtensionContributes,
    /// Extension icon path (relative to extension directory)
    #[serde(default)]
    pub icon: Option<String>,
    /// Extension repository URL
    #[serde(default)]
    pub repository: Option<String>,
    /// Minimum Cortex Desktop version required
    #[serde(default)]
    pub engines: Option<EngineRequirements>,
    /// Extension keywords for search
    #[serde(default)]
    pub keywords: Vec<String>,
    /// Extension license
    #[serde(default)]
    pub license: Option<String>,
}

/// Engine requirements for compatibility checking
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct EngineRequirements {
    /// Minimum Cortex Desktop version
    #[serde(default)]
    pub Cortex: Option<String>,
}

/// Extension contributions - what the extension provides
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ExtensionContributes {
    /// Theme contributions
    #[serde(default)]
    pub themes: Vec<ThemeContribution>,
    /// Language contributions (syntax highlighting)
    #[serde(default)]
    pub languages: Vec<LanguageContribution>,
    /// Command contributions
    #[serde(default)]
    pub commands: Vec<CommandContribution>,
    /// Panel contributions
    #[serde(default)]
    pub panels: Vec<PanelContribution>,
    /// Settings contributions
    #[serde(default)]
    pub settings: Vec<SettingsContribution>,
    /// Keybinding contributions
    #[serde(default)]
    pub keybindings: Vec<KeybindingContribution>,
    /// Snippet contributions
    #[serde(default)]
    pub snippets: Vec<SnippetContribution>,
}

/// Theme contribution definition
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThemeContribution {
    /// Theme identifier
    pub id: String,
    /// Display label
    pub label: String,
    /// Path to theme JSON file
    pub path: String,
    /// UI theme type: "dark" or "light"
    #[serde(rename = "uiTheme", default = "default_ui_theme")]
    pub ui_theme: String,
}

fn default_ui_theme() -> String {
    "dark".to_string()
}

/// Language contribution definition
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LanguageContribution {
    /// Language identifier
    pub id: String,
    /// Display name
    pub name: String,
    /// File extensions associated with this language
    #[serde(default)]
    pub extensions: Vec<String>,
    /// File aliases
    #[serde(default)]
    pub aliases: Vec<String>,
    /// Path to TextMate grammar file
    #[serde(default)]
    pub grammar: Option<String>,
    /// Path to language configuration file
    #[serde(default)]
    pub configuration: Option<String>,
    /// MIME types
    #[serde(rename = "mimetypes", default)]
    pub mime_types: Vec<String>,
}

/// Command contribution definition
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandContribution {
    /// Command identifier
    pub command: String,
    /// Display title
    pub title: String,
    /// Category for grouping
    #[serde(default)]
    pub category: Option<String>,
    /// Icon path or icon identifier
    #[serde(default)]
    pub icon: Option<String>,
    /// Enablement condition
    #[serde(default)]
    pub enablement: Option<String>,
}

/// Panel contribution definition
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PanelContribution {
    /// Panel identifier
    pub id: String,
    /// Display title
    pub title: String,
    /// Icon path or identifier
    #[serde(default)]
    pub icon: Option<String>,
    /// Panel location: "left", "right", "bottom"
    #[serde(default = "default_panel_location")]
    pub location: String,
    /// Path to panel component
    #[serde(default)]
    pub component: Option<String>,
}

fn default_panel_location() -> String {
    "left".to_string()
}

/// Settings contribution definition
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingsContribution {
    /// Settings group title
    pub title: String,
    /// Settings properties
    pub properties: HashMap<String, SettingsProperty>,
}

/// Individual setting property
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingsProperty {
    /// Setting type: "string", "boolean", "number", "array", "object"
    #[serde(rename = "type")]
    pub property_type: String,
    /// Default value
    #[serde(default)]
    pub default: Option<serde_json::Value>,
    /// Setting description
    #[serde(default)]
    pub description: Option<String>,
    /// Enum values (for dropdown)
    #[serde(rename = "enum", default)]
    pub enum_values: Option<Vec<serde_json::Value>>,
    /// Enum descriptions
    #[serde(rename = "enumDescriptions", default)]
    pub enum_descriptions: Option<Vec<String>>,
}

/// Keybinding contribution definition
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeybindingContribution {
    /// Associated command
    pub command: String,
    /// Key combination
    pub key: String,
    /// macOS key combination override
    #[serde(default)]
    pub mac: Option<String>,
    /// When condition
    #[serde(default)]
    pub when: Option<String>,
}

/// Snippet contribution definition
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnippetContribution {
    /// Language scope
    pub language: String,
    /// Path to snippets file
    pub path: String,
}

/// Extension runtime state
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Extension {
    /// Extension manifest
    pub manifest: ExtensionManifest,
    /// Path to extension directory
    pub path: PathBuf,
    /// Whether the extension is enabled
    pub enabled: bool,
    /// Installation source
    #[serde(default)]
    pub source: ExtensionSource,
}

/// Extension installation source
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ExtensionSource {
    #[default]
    Local,
    Marketplace,
    Git,
}

// ============================================================================
// Extension Host Path Resolution
// ============================================================================

/// Environment variable name for custom extension host path
const EXTENSION_HOST_ENV_VAR: &str = "cortex_EXTENSION_HOST_PATH";

/// Relative path to extension host script from various base directories
const EXTENSION_HOST_RELATIVE_PATH: &str = "extension-host/dist/index.js";

/// Resolve the extension host script path using multiple fallback strategies.
///
/// Resolution order:
/// 1. Environment variable `cortex_EXTENSION_HOST_PATH` (if set)
/// 2. Tauri resource directory (for bundled apps)
/// 3. Relative to current executable (for portable installs)
/// 4. Standard install locations:
///    - Windows: %LOCALAPPDATA%\Cortex\extension-host\dist\index.js
///    - macOS: ~/Library/Application Support/Cortex/extension-host/dist/index.js
///    - Linux: ~/.local/share/Cortex/extension-host/dist/index.js
/// 5. Development paths relative to the desktop directory
fn resolve_extension_host_path(app: &AppHandle) -> Result<PathBuf, String> {
    // 1. Check environment variable first (highest priority for custom deployments)
    if let Ok(env_path) = std::env::var(EXTENSION_HOST_ENV_VAR) {
        let path = PathBuf::from(&env_path);
        if path.exists() {
            info!("Using extension host from environment variable: {:?}", path);
            return Ok(path);
        }
        warn!(
            "Extension host path from {} does not exist: {:?}",
            EXTENSION_HOST_ENV_VAR, path
        );
    }

    // 2. Check Tauri resource directory (bundled app)
    if let Ok(resource_dir) = app.path().resource_dir() {
        let path = resource_dir.join(EXTENSION_HOST_RELATIVE_PATH);
        if path.exists() {
            info!("Using extension host from resource directory: {:?}", path);
            return Ok(path);
        }
    }

    // 3. Check relative to current executable (portable installs)
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            // Check sibling directory
            let path = exe_dir.join(EXTENSION_HOST_RELATIVE_PATH);
            if path.exists() {
                info!("Using extension host relative to executable: {:?}", path);
                return Ok(path);
            }

            // Check one level up (common for app bundles)
            if let Some(parent_dir) = exe_dir.parent() {
                let path = parent_dir.join(EXTENSION_HOST_RELATIVE_PATH);
                if path.exists() {
                    info!("Using extension host from parent directory: {:?}", path);
                    return Ok(path);
                }

                // Check in Resources subdirectory (macOS app bundle structure)
                let path = parent_dir
                    .join("Resources")
                    .join(EXTENSION_HOST_RELATIVE_PATH);
                if path.exists() {
                    info!("Using extension host from Resources: {:?}", path);
                    return Ok(path);
                }
            }
        }
    }

    // 4. Check standard platform-specific install locations
    if let Some(data_dir) = get_platform_data_dir() {
        let path = data_dir.join("Cortex").join(EXTENSION_HOST_RELATIVE_PATH);
        if path.exists() {
            info!(
                "Using extension host from platform data directory: {:?}",
                path
            );
            return Ok(path);
        }
    }

    // 5. Development fallback: check relative to known development paths
    // Uses home directory to construct development-relative paths
    if let Some(home_dir) = dirs::home_dir() {
        // Common development locations
        let dev_locations = [
            // Relative to home for development
            home_dir
                .join("orion")
                .join("desktop")
                .join(EXTENSION_HOST_RELATIVE_PATH),
            home_dir
                .join("Documents")
                .join("orion")
                .join("desktop")
                .join(EXTENSION_HOST_RELATIVE_PATH),
            // orion_code folder (common development setup)
            home_dir
                .join("Documents")
                .join("orion_code")
                .join("orion")
                .join("desktop")
                .join(EXTENSION_HOST_RELATIVE_PATH),
            home_dir
                .join("orion_code")
                .join("orion")
                .join("desktop")
                .join(EXTENSION_HOST_RELATIVE_PATH),
            home_dir
                .join("Projects")
                .join("orion")
                .join("desktop")
                .join(EXTENSION_HOST_RELATIVE_PATH),
            home_dir
                .join("Projects")
                .join("orion_code")
                .join("orion")
                .join("desktop")
                .join(EXTENSION_HOST_RELATIVE_PATH),
            home_dir
                .join("dev")
                .join("orion")
                .join("desktop")
                .join(EXTENSION_HOST_RELATIVE_PATH),
            home_dir
                .join("dev")
                .join("orion_code")
                .join("orion")
                .join("desktop")
                .join(EXTENSION_HOST_RELATIVE_PATH),
            // Code folder (Windows common)
            home_dir
                .join("Code")
                .join("orion")
                .join("desktop")
                .join(EXTENSION_HOST_RELATIVE_PATH),
            home_dir
                .join("Code")
                .join("orion_code")
                .join("orion")
                .join("desktop")
                .join(EXTENSION_HOST_RELATIVE_PATH),
        ];

        for path in &dev_locations {
            if path.exists() {
                info!("Using extension host from development path: {:?}", path);
                return Ok(path.clone());
            }
        }
    }

    // 6. Also try current working directory for development
    if let Ok(cwd) = std::env::current_dir() {
        // Check if we're in the desktop directory or its parent
        let cwd_path = cwd.join(EXTENSION_HOST_RELATIVE_PATH);
        if cwd_path.exists() {
            info!(
                "Using extension host from current directory: {:?}",
                cwd_path
            );
            return Ok(cwd_path);
        }
        // Check desktop subdirectory
        let desktop_path = cwd.join("desktop").join(EXTENSION_HOST_RELATIVE_PATH);
        if desktop_path.exists() {
            info!(
                "Using extension host from desktop subdirectory: {:?}",
                desktop_path
            );
            return Ok(desktop_path);
        }
    }

    // If nothing found, return the expected resource path for a clearer error message
    let default_path = app
        .path()
        .resource_dir()
        .map(|d| d.join(EXTENSION_HOST_RELATIVE_PATH))
        .unwrap_or_else(|_| PathBuf::from(EXTENSION_HOST_RELATIVE_PATH));

    Err(format!(
        "Extension host script not found. Searched locations:\n\
         - Environment variable: ${}\n\
         - Resource directory\n\
         - Relative to executable\n\
         - Platform data directory\n\
         - Development paths\n\n\
         Expected path: {:?}\n\n\
         To fix this, either:\n\
         1. Set {} environment variable to the script path\n\
         2. Install the extension host in the standard location\n\
         3. Ensure the app is properly bundled with resources",
        EXTENSION_HOST_ENV_VAR, default_path, EXTENSION_HOST_ENV_VAR
    ))
}

/// Get the platform-specific application data directory
fn get_platform_data_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var("LOCALAPPDATA").ok().map(PathBuf::from)
    }

    #[cfg(target_os = "macos")]
    {
        dirs::home_dir().map(|h| h.join("Library").join("Application Support"))
    }

    #[cfg(target_os = "linux")]
    {
        std::env::var("XDG_DATA_HOME")
            .ok()
            .map(PathBuf::from)
            .or_else(|| dirs::home_dir().map(|h| h.join(".local").join("share")))
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        dirs::data_dir()
    }
}

// ============================================================================
// Extension Host Process Management
// ============================================================================

/// Extension host process management
#[derive(Debug)]
pub struct ExtensionHost {
    child: Option<Arc<Mutex<Child>>>,
    tx: Option<tokio::sync::mpsc::UnboundedSender<String>>,
}

impl ExtensionHost {
    pub fn new() -> Self {
        Self {
            child: None,
            tx: None,
        }
    }

    pub fn start(&mut self, app: &AppHandle, extensions: Vec<PathBuf>) -> Result<(), String> {
        info!("Starting extension host...");

        // Resolve extension host script path using multiple fallback strategies
        let host_script = resolve_extension_host_path(app)?;

        if !host_script.exists() {
            return Err(format!(
                "Extension host script not found at {:?}",
                host_script
            ));
        }

        let mut child = Command::new("node")
            .arg(host_script)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|e| format!("Failed to spawn extension host: {}", e))?;

        let stdin = child.stdin.take().ok_or("Failed to open stdin")?;
        let stdout = child.stdout.take().ok_or("Failed to open stdout")?;

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
        self.tx = Some(tx);

        // Thread to write to stdin
        std::thread::spawn(move || {
            let mut stdin = stdin;
            while let Some(msg) = rx.blocking_recv() {
                if let Err(e) = writeln!(stdin, "{}", msg) {
                    error!("Failed to write to extension host: {}", e);
                    break;
                }
            }
        });

        // Thread to read from stdout
        let app_handle = app.clone();
        std::thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines() {
                if let Ok(line) = line {
                    handle_host_message(&app_handle, line);
                }
            }
        });

        self.child = Some(Arc::new(Mutex::new(child)));

        // Send loadExtensions request
        let extension_paths: Vec<String> = extensions
            .iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect();

        let request = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 0,
            "method": "loadExtensions",
            "params": {
                "extensions": extension_paths
            }
        });

        self.send(serde_json::to_string(&request).unwrap());

        Ok(())
    }

    pub fn send(&self, message: String) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(message);
        }
    }

    pub fn stop(&mut self) {
        if let Some(child_arc) = self.child.take() {
            if let Ok(mut child) = child_arc.lock() {
                let _ = child.kill();
            }
        }
    }
}

fn handle_host_message(app: &AppHandle, line: String) {
    let msg: serde_json::Value = match serde_json::from_str(&line) {
        Ok(v) => v,
        Err(_) => return,
    };

    if let Some(method) = msg.get("method").and_then(|m| m.as_str()) {
        match method {
            "ready" => {
                info!("Extension host is ready");
            }
            "registerCommand" => {
                let command = msg["params"]["command"].as_str().unwrap_or_default();
                info!("Extension registered command: {}", command);
                // In a real implementation, we would store this to route commands correctly
            }
            "showInformationMessage" => {
                let message = msg["params"]["message"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string();
                let id = msg.get("id").and_then(|i| i.as_u64());

                info!("Extension showInformationMessage: {}", message);

                // Show notification using tauri emit
                let app_handle = app.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = app_handle.emit(
                        "extension:notification",
                        serde_json::json!({
                            "type": "info",
                            "message": message
                        }),
                    );

                    if let Some(id) = id {
                        // Send response back
                        let response = serde_json::json!({
                            "jsonrpc": "2.0",
                            "id": id,
                            "result": null
                        });

                        if let Ok(manager) = app_handle.state::<ExtensionsState>().0.lock() {
                            if let Some(host) = &manager.host {
                                host.send(serde_json::to_string(&response).unwrap());
                            }
                        }
                    }
                });
            }
            _ => warn!("Unknown method from extension host: {}", method),
        }
    }
}

/// State for managing extensions
#[derive(Clone)]
pub struct ExtensionsState(pub Arc<Mutex<ExtensionsManager>>);

/// Extension manager implementation
#[derive(Default)]
pub struct ExtensionsManager {
    /// Loaded extensions
    pub extensions: HashMap<String, Extension>,
    /// Extensions directory path
    pub extensions_dir: PathBuf,
    /// Enabled extensions (persisted)
    pub enabled_extensions: HashMap<String, bool>,
    /// Extension host process
    pub host: Option<ExtensionHost>,
}

impl ExtensionsManager {
    /// Create a new extensions manager
    pub fn new() -> Self {
        let extensions_dir = extensions_directory_path();
        Self {
            extensions: HashMap::new(),
            extensions_dir,
            enabled_extensions: HashMap::new(),
            host: None,
        }
    }

    /// Start the extension host
    pub fn start_host(&mut self, app: &AppHandle) -> Result<(), String> {
        let mut host = ExtensionHost::new();
        let enabled_extensions = self.get_enabled_extensions();
        let paths = enabled_extensions.iter().map(|e| e.path.clone()).collect();
        host.start(app, paths)?;
        self.host = Some(host);
        Ok(())
    }

    /// Load all extensions from the extensions directory
    pub fn load_extensions(&mut self) -> Result<Vec<Extension>, String> {
        // Ensure extensions directory exists
        if !self.extensions_dir.exists() {
            fs::create_dir_all(&self.extensions_dir)
                .map_err(|e| format!("Failed to create extensions directory: {}", e))?;
        }

        // Load enabled state from config
        self.load_enabled_state();

        let mut loaded = Vec::new();

        // Read extensions directory
        let entries = fs::read_dir(&self.extensions_dir)
            .map_err(|e| format!("Failed to read extensions directory: {}", e))?;

        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                match self.load_extension(&path) {
                    Ok(ext) => {
                        info!(
                            "Loaded extension: {} v{}",
                            ext.manifest.name, ext.manifest.version
                        );
                        loaded.push(ext);
                    }
                    Err(e) => {
                        warn!("Failed to load extension from {:?}: {}", path, e);
                    }
                }
            }
        }

        Ok(loaded)
    }

    /// Load a single extension from a directory
    pub fn load_extension(&mut self, path: &PathBuf) -> Result<Extension, String> {
        let manifest_path = path.join("extension.json");

        if !manifest_path.exists() {
            return Err(format!("No extension.json found in {:?}", path));
        }

        let manifest_content = fs::read_to_string(&manifest_path)
            .map_err(|e| format!("Failed to read extension.json: {}", e))?;

        let manifest: ExtensionManifest = serde_json::from_str(&manifest_content)
            .map_err(|e| format!("Failed to parse extension.json: {}", e))?;

        let enabled = self
            .enabled_extensions
            .get(&manifest.name)
            .copied()
            .unwrap_or(true);

        let extension = Extension {
            manifest: manifest.clone(),
            path: path.clone(),
            enabled,
            source: ExtensionSource::Local,
        };

        self.extensions
            .insert(manifest.name.clone(), extension.clone());

        Ok(extension)
    }

    /// Enable an extension
    pub fn enable_extension(&mut self, name: &str) -> Result<(), String> {
        if let Some(ext) = self.extensions.get_mut(name) {
            ext.enabled = true;
            self.enabled_extensions.insert(name.to_string(), true);
            self.save_enabled_state();
            info!("Enabled extension: {}", name);
            Ok(())
        } else {
            Err(format!("Extension not found: {}", name))
        }
    }

    /// Disable an extension
    pub fn disable_extension(&mut self, name: &str) -> Result<(), String> {
        if let Some(ext) = self.extensions.get_mut(name) {
            ext.enabled = false;
            self.enabled_extensions.insert(name.to_string(), false);
            self.save_enabled_state();
            info!("Disabled extension: {}", name);
            Ok(())
        } else {
            Err(format!("Extension not found: {}", name))
        }
    }

    /// Uninstall an extension
    pub fn uninstall_extension(&mut self, name: &str) -> Result<(), String> {
        if let Some(ext) = self.extensions.remove(name) {
            fs::remove_dir_all(&ext.path)
                .map_err(|e| format!("Failed to remove extension directory: {}", e))?;
            self.enabled_extensions.remove(name);
            self.save_enabled_state();
            info!("Uninstalled extension: {}", name);
            Ok(())
        } else {
            Err(format!("Extension not found: {}", name))
        }
    }

    /// Install an extension from a path (copy to extensions directory)
    pub fn install_extension(&mut self, source_path: &PathBuf) -> Result<Extension, String> {
        // Read the manifest to get the extension name
        let manifest_path = source_path.join("extension.json");
        if !manifest_path.exists() {
            return Err("No extension.json found in source".to_string());
        }

        let manifest_content = fs::read_to_string(&manifest_path)
            .map_err(|e| format!("Failed to read extension.json: {}", e))?;

        let manifest: ExtensionManifest = serde_json::from_str(&manifest_content)
            .map_err(|e| format!("Failed to parse extension.json: {}", e))?;

        let target_dir = self.extensions_dir.join(&manifest.name);

        // Remove existing installation if present
        if target_dir.exists() {
            fs::remove_dir_all(&target_dir)
                .map_err(|e| format!("Failed to remove existing extension: {}", e))?;
        }

        // Copy extension to extensions directory
        copy_dir_recursive(source_path, &target_dir)
            .map_err(|e| format!("Failed to copy extension: {}", e))?;

        // Load the newly installed extension
        self.load_extension(&target_dir)
    }

    /// Get all extensions
    pub fn get_extensions(&self) -> Vec<Extension> {
        self.extensions.values().cloned().collect()
    }

    /// Get enabled extensions only
    pub fn get_enabled_extensions(&self) -> Vec<Extension> {
        self.extensions
            .values()
            .filter(|e| e.enabled)
            .cloned()
            .collect()
    }

    /// Get extension by name
    pub fn get_extension(&self, name: &str) -> Option<Extension> {
        self.extensions.get(name).cloned()
    }

    /// Load enabled state from config file
    fn load_enabled_state(&mut self) {
        let config_path = self.extensions_dir.join(".enabled.json");
        if config_path.exists() {
            if let Ok(content) = fs::read_to_string(&config_path) {
                if let Ok(enabled) = serde_json::from_str::<HashMap<String, bool>>(&content) {
                    self.enabled_extensions = enabled;
                }
            }
        }
    }

    /// Save enabled state to config file
    fn save_enabled_state(&self) {
        let config_path = self.extensions_dir.join(".enabled.json");
        if let Ok(content) = serde_json::to_string_pretty(&self.enabled_extensions) {
            let _ = fs::write(&config_path, content);
        }
    }
}

/// Preload extensions at startup (called from lib.rs setup)
/// This is called during app initialization to avoid IPC delay later
pub fn preload_extensions(app: &AppHandle) -> Result<(), String> {
    let extensions_state: tauri::State<'_, ExtensionsState> = app.state();
    let state_clone = extensions_state.0.clone();

    let mut guard = state_clone
        .lock()
        .map_err(|e| format!("Lock error: {}", e))?;

    match guard.load_extensions() {
        Ok(extensions) => {
            info!("Preloaded {} extensions", extensions.len());
            Ok(())
        }
        Err(e) => {
            warn!("Failed to preload extensions: {}", e);
            Err(e)
        }
    }
}

/// Get the extensions directory path (internal helper)
fn extensions_directory_path() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".cortex")
        .join("extensions")
}

/// Recursively copy a directory
fn copy_dir_recursive(src: &PathBuf, dst: &PathBuf) -> std::io::Result<()> {
    if !dst.exists() {
        fs::create_dir_all(dst)?;
    }

    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());

        if file_type.is_dir() {
            copy_dir_recursive(&src_path, &dst_path)?;
        } else {
            fs::copy(&src_path, &dst_path)?;
        }
    }

    Ok(())
}

// ============================================================================
// Tauri Commands
// ============================================================================

/// Get all loaded extensions
#[tauri::command]
pub async fn get_extensions(app: AppHandle) -> Result<Vec<Extension>, String> {
    let state = app.state::<ExtensionsState>();
    let manager = state.0.lock().map_err(|_| "Failed to acquire lock")?;
    Ok(manager.get_extensions())
}

/// Get enabled extensions only
#[tauri::command]
pub async fn get_enabled_extensions(app: AppHandle) -> Result<Vec<Extension>, String> {
    let state = app.state::<ExtensionsState>();
    let manager = state.0.lock().map_err(|_| "Failed to acquire lock")?;
    Ok(manager.get_enabled_extensions())
}

/// Get a single extension by name
#[tauri::command]
pub async fn get_extension(app: AppHandle, name: String) -> Result<Option<Extension>, String> {
    let state = app.state::<ExtensionsState>();
    let manager = state.0.lock().map_err(|_| "Failed to acquire lock")?;
    Ok(manager.get_extension(&name))
}

/// Load/reload all extensions (uses cache if already loaded)
#[tauri::command]
pub async fn load_extensions(app: AppHandle) -> Result<Vec<Extension>, String> {
    let state = app.state::<ExtensionsState>();
    let mut manager = state.0.lock().map_err(|_| "Failed to acquire lock")?;

    // Fast path: if extensions are already loaded and host is running, return cached
    if !manager.extensions.is_empty() && manager.host.is_some() {
        return Ok(manager.get_extensions());
    }

    let extensions = manager.load_extensions()?;

    // Start or restart the host
    if let Some(mut host) = manager.host.take() {
        host.stop();
    }
    manager.start_host(&app)?;

    Ok(extensions)
}

/// Enable an extension
#[tauri::command]
pub async fn enable_extension(app: AppHandle, name: String) -> Result<(), String> {
    let state = app.state::<ExtensionsState>();
    let mut manager = state.0.lock().map_err(|_| "Failed to acquire lock")?;
    manager.enable_extension(&name)
}

/// Disable an extension
#[tauri::command]
pub async fn disable_extension(app: AppHandle, name: String) -> Result<(), String> {
    let state = app.state::<ExtensionsState>();
    let mut manager = state.0.lock().map_err(|_| "Failed to acquire lock")?;
    manager.disable_extension(&name)
}

/// Uninstall an extension
#[tauri::command]
pub async fn uninstall_extension(app: AppHandle, name: String) -> Result<(), String> {
    let state = app.state::<ExtensionsState>();
    let mut manager = state.0.lock().map_err(|_| "Failed to acquire lock")?;
    manager.uninstall_extension(&name)
}

/// Install an extension from a local path
#[tauri::command]
pub async fn install_extension_from_path(
    app: AppHandle,
    path: String,
) -> Result<Extension, String> {
    let state = app.state::<ExtensionsState>();
    let mut manager = state.0.lock().map_err(|_| "Failed to acquire lock")?;
    let source_path = PathBuf::from(path);
    manager.install_extension(&source_path)
}

/// Get the extensions directory path
#[tauri::command]
pub async fn get_extensions_directory() -> Result<String, String> {
    Ok(extensions_directory_path().to_string_lossy().to_string())
}

/// Open extensions directory in file explorer
#[tauri::command]
pub async fn open_extensions_directory() -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let extensions_dir = extensions_directory_path();

        // Ensure directory exists
        if !extensions_dir.exists() {
            fs::create_dir_all(&extensions_dir)
                .map_err(|e| format!("Failed to create extensions directory: {}", e))?;
        }

        open::that(&extensions_dir).map_err(|e| format!("Failed to open directory: {}", e))
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Validate an extension manifest
#[tauri::command]
pub async fn validate_extension_manifest(
    manifest_json: String,
) -> Result<ExtensionManifest, String> {
    serde_json::from_str(&manifest_json).map_err(|e| format!("Invalid manifest: {}", e))
}

// ============================================================================
// Marketplace Integration (Mock for now)
// ============================================================================

/// Marketplace extension listing
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketplaceExtension {
    pub name: String,
    pub version: String,
    pub description: String,
    pub author: String,
    pub downloads: u64,
    pub rating: f32,
    pub icon_url: Option<String>,
    pub repository_url: Option<String>,
    pub download_url: String,
    pub categories: Vec<String>,
    pub updated_at: String,
}

/// Search marketplace extensions (mock implementation)
#[tauri::command]
pub async fn search_marketplace(
    query: String,
    _category: Option<String>,
) -> Result<Vec<MarketplaceExtension>, String> {
    // Mock marketplace data
    let mock_extensions = vec![
        MarketplaceExtension {
            name: "Cortex-theme-dracula".to_string(),
            version: "1.0.0".to_string(),
            description: "Dracula theme for Cortex Desktop".to_string(),
            author: "Cortex Community".to_string(),
            downloads: 12500,
            rating: 4.8,
            icon_url: None,
            repository_url: Some("https://github.com/Cortex/theme-dracula".to_string()),
            download_url: "https://marketplace.cortex.ai/extensions/Cortex-theme-dracula"
                .to_string(),
            categories: vec!["Themes".to_string()],
            updated_at: "2024-12-20".to_string(),
        },
        MarketplaceExtension {
            name: "Cortex-language-rust".to_string(),
            version: "2.1.0".to_string(),
            description: "Enhanced Rust language support with syntax highlighting".to_string(),
            author: "Cortex Team".to_string(),
            downloads: 45000,
            rating: 4.9,
            icon_url: None,
            repository_url: Some("https://github.com/Cortex/language-rust".to_string()),
            download_url: "https://marketplace.cortex.ai/extensions/Cortex-language-rust"
                .to_string(),
            categories: vec!["Languages".to_string()],
            updated_at: "2024-12-18".to_string(),
        },
        MarketplaceExtension {
            name: "Cortex-ai-assistant".to_string(),
            version: "1.5.0".to_string(),
            description: "AI-powered coding assistant panel".to_string(),
            author: "Cortex Team".to_string(),
            downloads: 78000,
            rating: 4.7,
            icon_url: None,
            repository_url: Some("https://github.com/Cortex/ai-assistant".to_string()),
            download_url: "https://marketplace.cortex.ai/extensions/Cortex-ai-assistant"
                .to_string(),
            categories: vec!["Panels".to_string(), "AI".to_string()],
            updated_at: "2024-12-22".to_string(),
        },
    ];

    // Filter by query
    let query_lower = query.to_lowercase();
    let filtered: Vec<MarketplaceExtension> = mock_extensions
        .into_iter()
        .filter(|ext| {
            query.is_empty()
                || ext.name.to_lowercase().contains(&query_lower)
                || ext.description.to_lowercase().contains(&query_lower)
                || ext.author.to_lowercase().contains(&query_lower)
        })
        .collect();

    Ok(filtered)
}

/// Get featured marketplace extensions
#[tauri::command]
pub async fn get_featured_extensions() -> Result<Vec<MarketplaceExtension>, String> {
    search_marketplace(String::new(), None).await
}

/// Install extension from marketplace
///
/// This downloads the extension from the marketplace, extracts it, and installs it.
/// Supports both .zip packages and direct git repository clones.
#[tauri::command]
pub async fn install_from_marketplace(
    app: AppHandle,
    extension_name: String,
) -> Result<Extension, String> {
    info!("Installing extension from marketplace: {}", extension_name);

    // Search for the extension in the marketplace
    let extensions = search_marketplace(extension_name.clone(), None).await?;
    let ext_info = extensions
        .iter()
        .find(|e| e.name == extension_name)
        .ok_or_else(|| format!("Extension '{}' not found in marketplace", extension_name))?
        .clone();

    // Create a temp directory for download (blocking operation)
    let extension_name_clone = extension_name.clone();
    let temp_dir = tokio::task::spawn_blocking(move || {
        let temp_dir = std::env::temp_dir().join(format!("cortex_ext_{}", extension_name_clone));
        if temp_dir.exists() {
            fs::remove_dir_all(&temp_dir)
                .map_err(|e| format!("Failed to clean temp directory: {}", e))?;
        }
        fs::create_dir_all(&temp_dir)
            .map_err(|e| format!("Failed to create temp directory: {}", e))?;
        Ok::<_, String>(temp_dir)
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))??;

    // Try to download from repository URL if available (git clone)
    if let Some(repo_url) = &ext_info.repository_url {
        if repo_url.contains("github.com") || repo_url.ends_with(".git") {
            match clone_extension_from_git(repo_url, &temp_dir).await {
                Ok(_) => {
                    info!("Successfully cloned extension from git");
                    // Install from the cloned directory (lock scope limited to avoid holding across await)
                    let extension = {
                        let state = app.state::<ExtensionsState>();
                        let mut manager = state.0.lock().map_err(|_| "Lock error")?;
                        let mut ext = manager.install_extension(&temp_dir)?;
                        ext.source = ExtensionSource::Marketplace;
                        ext
                    };

                    // Clean up temp dir (blocking operation) - lock is released here
                    let temp_dir_clone = temp_dir.clone();
                    let _ =
                        tokio::task::spawn_blocking(move || fs::remove_dir_all(&temp_dir_clone))
                            .await;

                    // Emit event
                    let _ = app.emit("extension:installed", &extension);
                    return Ok(extension);
                }
                Err(e) => {
                    warn!("Git clone failed, trying download URL: {}", e);
                }
            }
        }
    }

    // Fall back to download URL (zip package)
    let download_path = temp_dir.join(format!("{}.zip", extension_name));
    download_extension_package(&ext_info.download_url, &download_path).await?;

    // Extract the zip package
    let extract_dir = temp_dir.join("extracted");
    extract_zip_package(&download_path, &extract_dir)?;

    // Find the extension root (may be in a subdirectory)
    let ext_root = find_extension_root(&extract_dir)?;

    // Install the extension (lock scope limited to avoid holding across await)
    let extension = {
        let state = app.state::<ExtensionsState>();
        let mut manager = state.0.lock().map_err(|_| "Lock error")?;
        let mut ext = manager.install_extension(&ext_root)?;
        ext.source = ExtensionSource::Marketplace;
        ext
    };

    // Clean up temp dir (blocking operation) - lock is released here
    let temp_dir_clone = temp_dir.clone();
    let _ = tokio::task::spawn_blocking(move || fs::remove_dir_all(&temp_dir_clone)).await;

    // Emit event
    let _ = app.emit("extension:installed", &extension);

    info!("Successfully installed extension: {}", extension_name);
    Ok(extension)
}

/// Clone an extension from a git repository
async fn clone_extension_from_git(
    repo_url: &str,
    target_dir: &std::path::Path,
) -> Result<(), String> {
    let repo_url = repo_url.to_string();
    let target_dir = target_dir.to_path_buf();

    tokio::task::spawn_blocking(move || {
        let output = std::process::Command::new("git")
            .args([
                "clone",
                "--depth",
                "1",
                &repo_url,
                &target_dir.to_string_lossy(),
            ])
            .output()
            .map_err(|e| format!("Failed to run git: {}", e))?;

        if !output.status.success() {
            return Err(format!(
                "Git clone failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }

        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Download an extension package from a URL
async fn download_extension_package(
    url: &str,
    target_path: &std::path::Path,
) -> Result<(), String> {
    use std::io::Write;

    let response = reqwest::get(url)
        .await
        .map_err(|e| format!("Failed to download extension: {}", e))?;

    if !response.status().is_success() {
        return Err(format!(
            "Download failed with status: {}",
            response.status()
        ));
    }

    let bytes = response
        .bytes()
        .await
        .map_err(|e| format!("Failed to read response: {}", e))?;

    let mut file =
        fs::File::create(target_path).map_err(|e| format!("Failed to create file: {}", e))?;

    file.write_all(&bytes)
        .map_err(|e| format!("Failed to write file: {}", e))?;

    Ok(())
}

/// Extract a zip package to a directory
fn extract_zip_package(
    zip_path: &std::path::Path,
    target_dir: &std::path::Path,
) -> Result<(), String> {
    use std::io::Read;

    let file = fs::File::open(zip_path).map_err(|e| format!("Failed to open zip file: {}", e))?;

    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| format!("Failed to read zip archive: {}", e))?;

    fs::create_dir_all(target_dir)
        .map_err(|e| format!("Failed to create extraction directory: {}", e))?;

    for i in 0..archive.len() {
        let mut file = archive
            .by_index(i)
            .map_err(|e| format!("Failed to read zip entry: {}", e))?;

        let outpath = match file.enclosed_name() {
            Some(path) => target_dir.join(path),
            None => continue,
        };

        if file.name().ends_with('/') {
            fs::create_dir_all(&outpath)
                .map_err(|e| format!("Failed to create directory: {}", e))?;
        } else {
            if let Some(p) = outpath.parent() {
                if !p.exists() {
                    fs::create_dir_all(p)
                        .map_err(|e| format!("Failed to create parent directory: {}", e))?;
                }
            }
            let mut outfile =
                fs::File::create(&outpath).map_err(|e| format!("Failed to create file: {}", e))?;
            std::io::copy(&mut file, &mut outfile)
                .map_err(|e| format!("Failed to extract file: {}", e))?;
        }

        // Set permissions on Unix
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if let Some(mode) = file.unix_mode() {
                fs::set_permissions(&outpath, fs::Permissions::from_mode(mode)).ok();
            }
        }
    }

    Ok(())
}

/// Find the extension root directory (contains extension.json)
fn find_extension_root(dir: &std::path::Path) -> Result<std::path::PathBuf, String> {
    // Check if extension.json is at the root
    if dir.join("extension.json").exists() {
        return Ok(dir.to_path_buf());
    }

    // Check one level deep (common for GitHub releases)
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() && path.join("extension.json").exists() {
                return Ok(path);
            }
        }
    }

    Err("Could not find extension.json in the package".to_string())
}

// ============================================================================
// Extension API - Theme Management
// ============================================================================

/// Theme definition loaded from extension
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtensionTheme {
    /// Theme identifier
    pub id: String,
    /// Display name
    pub name: String,
    /// Extension that provides this theme
    pub extension_name: String,
    /// Theme type
    pub ui_theme: String,
    /// Theme colors and tokens
    pub colors: serde_json::Value,
}

/// Get all available themes from enabled extensions
#[tauri::command]
pub async fn get_extension_themes(app: AppHandle) -> Result<Vec<ExtensionTheme>, String> {
    let state = app.state::<ExtensionsState>();
    let extensions = {
        let manager = state.0.lock().map_err(|_| "Failed to acquire lock")?;
        manager.get_enabled_extensions()
    };

    tokio::task::spawn_blocking(move || {
        let mut themes = Vec::new();

        for ext in extensions {
            for theme_contrib in &ext.manifest.contributes.themes {
                let theme_path = ext.path.join(&theme_contrib.path);
                if theme_path.exists() {
                    if let Ok(content) = fs::read_to_string(&theme_path) {
                        if let Ok(colors) = serde_json::from_str::<serde_json::Value>(&content) {
                            themes.push(ExtensionTheme {
                                id: theme_contrib.id.clone(),
                                name: theme_contrib.label.clone(),
                                extension_name: ext.manifest.name.clone(),
                                ui_theme: theme_contrib.ui_theme.clone(),
                                colors,
                            });
                        }
                    }
                }
            }
        }

        Ok(themes)
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

// ============================================================================
// Extension API - Command Management
// ============================================================================

/// Get all commands from enabled extensions
#[tauri::command]
pub async fn get_extension_commands(app: AppHandle) -> Result<Vec<CommandContribution>, String> {
    let state = app.state::<ExtensionsState>();
    let manager = state.0.lock().map_err(|_| "Failed to acquire lock")?;

    let mut commands = Vec::new();

    for ext in manager.get_enabled_extensions() {
        commands.extend(ext.manifest.contributes.commands.clone());
    }

    Ok(commands)
}

// ============================================================================
// Extension API - Language Management
// ============================================================================

/// Get all language contributions from enabled extensions
#[tauri::command]
pub async fn get_extension_languages(app: AppHandle) -> Result<Vec<LanguageContribution>, String> {
    let state = app.state::<ExtensionsState>();
    let manager = state.0.lock().map_err(|_| "Failed to acquire lock")?;

    let mut languages = Vec::new();

    for ext in manager.get_enabled_extensions() {
        languages.extend(ext.manifest.contributes.languages.clone());
    }

    Ok(languages)
}

// ============================================================================
// Extension API - Panel Management
// ============================================================================

/// Get all panel contributions from enabled extensions
#[tauri::command]
pub async fn get_extension_panels(app: AppHandle) -> Result<Vec<PanelContribution>, String> {
    let state = app.state::<ExtensionsState>();
    let manager = state.0.lock().map_err(|_| "Failed to acquire lock")?;

    let mut panels = Vec::new();

    for ext in manager.get_enabled_extensions() {
        panels.extend(ext.manifest.contributes.panels.clone());
    }

    Ok(panels)
}

// ============================================================================
// Extension API - Settings Management
// ============================================================================

/// Get all settings contributions from enabled extensions
#[tauri::command]
pub async fn get_extension_settings(app: AppHandle) -> Result<Vec<SettingsContribution>, String> {
    let state = app.state::<ExtensionsState>();
    let manager = state.0.lock().map_err(|_| "Failed to acquire lock")?;

    let mut settings = Vec::new();

    for ext in manager.get_enabled_extensions() {
        settings.extend(ext.manifest.contributes.settings.clone());
    }

    Ok(settings)
}

// ============================================================================
// Extension API - Keybinding Management
// ============================================================================

/// Get all keybinding contributions from enabled extensions
#[tauri::command]
pub async fn get_extension_keybindings(
    app: AppHandle,
) -> Result<Vec<KeybindingContribution>, String> {
    let state = app.state::<ExtensionsState>();
    let manager = state.0.lock().map_err(|_| "Failed to acquire lock")?;

    let mut keybindings = Vec::new();

    for ext in manager.get_enabled_extensions() {
        keybindings.extend(ext.manifest.contributes.keybindings.clone());
    }

    Ok(keybindings)
}

// ============================================================================
// Extension API - Snippet Management
// ============================================================================

/// Get all snippet contributions from enabled extensions
#[tauri::command]
pub async fn get_extension_snippets(app: AppHandle) -> Result<Vec<SnippetContribution>, String> {
    let state = app.state::<ExtensionsState>();
    let manager = state.0.lock().map_err(|_| "Failed to acquire lock")?;

    let mut snippets = Vec::new();

    for ext in manager.get_enabled_extensions() {
        snippets.extend(ext.manifest.contributes.snippets.clone());
    }

    Ok(snippets)
}

/// Execute a command in an extension
#[tauri::command]
pub async fn execute_extension_command(
    app: AppHandle,
    command: String,
    args: Option<Vec<serde_json::Value>>,
) -> Result<serde_json::Value, String> {
    let state = app.state::<ExtensionsState>();
    let manager = state.0.lock().map_err(|_| "Failed to acquire lock")?;

    if let Some(host) = &manager.host {
        let request = serde_json::json!({
            "jsonrpc": "2.0",
            "method": "executeCommand",
            "params": {
                "command": command,
                "args": args.unwrap_or_default()
            }
        });
        host.send(serde_json::to_string(&request).unwrap());
        Ok(serde_json::Value::Null)
    } else {
        Err("Extension host not running".to_string())
    }
}

/// Update an extension to a new version
///
/// This command handles updating an extension from the marketplace
/// to a newer version. It uninstalls the current version and installs
/// the new one, preserving user settings.
#[tauri::command]
pub async fn update_extension(app: AppHandle, name: String, version: String) -> Result<(), String> {
    info!("Updating extension {} to version {}", name, version);

    // First, disable the extension if enabled
    let was_enabled = {
        let state = app.state::<ExtensionsState>();
        let manager = state.0.lock().map_err(|_| "Failed to acquire lock")?;
        manager
            .extensions
            .get(&name)
            .map(|ext| ext.enabled)
            .unwrap_or(false)
    };

    // Uninstall the current version
    uninstall_extension(app.clone(), name.clone()).await?;

    // Install the new version from marketplace
    install_from_marketplace(app.clone(), name.clone()).await?;

    // Re-enable if it was previously enabled
    if was_enabled {
        enable_extension(app, name).await?;
    }

    Ok(())
}

// ============================================================================
// VS Code Compatibility Commands (Stub Implementations)
// ============================================================================
//
// These commands provide compatibility with VS Code extension API calls.
// They are called by the frontend when attempting to execute extension commands
// but full VS Code extension runtime compatibility is not yet implemented.

/// Execute a VS Code builtin command
///
/// This is called when trying to execute commands like `workbench.action.files.save`
/// that are VS Code builtins. Returns an error since we don't have a VS Code runtime.
#[tauri::command]
pub async fn vscode_execute_builtin_command(
    command: String,
    args: Vec<serde_json::Value>,
) -> Result<serde_json::Value, String> {
    tracing::debug!(
        "vscode_execute_builtin_command called: {} with {} args",
        command,
        args.len()
    );

    // Map common VS Code commands to Cortex equivalents where possible
    match command.as_str() {
        "workbench.action.files.save" => {
            // This should be handled by the frontend directly
            Ok(serde_json::Value::Null)
        }
        "workbench.action.files.saveAll" => {
            Ok(serde_json::Value::Null)
        }
        "workbench.action.closeActiveEditor" => {
            Ok(serde_json::Value::Null)
        }
        _ => {
            tracing::warn!(
                "VS Code builtin command '{}' is not implemented in Cortex",
                command
            );
            Err(format!(
                "VS Code command '{}' is not available in Cortex. This command requires VS Code extension runtime which is not yet implemented.",
                command
            ))
        }
    }
}

/// Execute an extension command
///
/// This is called when trying to execute commands contributed by extensions.
/// Returns an error since extension command execution is not fully implemented.
#[tauri::command]
pub async fn vscode_execute_command(
    command: String,
    args: Vec<serde_json::Value>,
) -> Result<serde_json::Value, String> {
    tracing::debug!(
        "vscode_execute_command called: {} with {} args",
        command,
        args.len()
    );

    tracing::warn!(
        "Extension command '{}' execution not implemented",
        command
    );
    Err(format!(
        "Extension command '{}' is not available. Extension command execution requires the VS Code extension host which is not yet fully implemented.",
        command
    ))
}

/// Get command palette items from extensions
///
/// Returns a list of commands that should appear in the command palette.
/// Currently returns an empty list since extension command discovery is not implemented.
#[tauri::command]
pub async fn vscode_get_command_palette_items(
    _app: AppHandle,
) -> Result<Vec<serde_json::Value>, String> {
    tracing::debug!("vscode_get_command_palette_items called");

    // Return empty list - no extension commands available yet
    // In the future, this would scan loaded extensions for contributed commands
    Ok(Vec::new())
}
