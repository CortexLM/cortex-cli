//! Configuration loading utilities.
//!
//! Supports multiple configuration formats:
//! - TOML (`.toml`) - Primary format
//! - JSON with comments (`.json`, `.jsonc`) - OpenCode-compatible format

use std::path::{Path, PathBuf};

use tracing::debug;

use super::project_config::{
    find_project_config, load_project_config, load_project_config_async, merge_configs,
};
use super::types::ConfigToml;

/// Configuration file name (TOML).
pub const CONFIG_FILE: &str = "config.toml";

/// Configuration file name (JSON).
pub const CONFIG_FILE_JSON: &str = "config.json";

/// Configuration file name (JSONC).
pub const CONFIG_FILE_JSONC: &str = "config.jsonc";

/// Environment variable for custom config file path.
pub const FABRIC_CONFIG_ENV: &str = "FABRIC_CONFIG";

/// Environment variable for custom config directory.
pub const FABRIC_CONFIG_DIR_ENV: &str = "FABRIC_CONFIG_DIR";

/// Find the Fabric home directory.
///
/// Checks in order:
/// 1. `FABRIC_CONFIG_DIR` environment variable
/// 2. `FABRIC_HOME` environment variable
/// 3. Default `~/.fabric` directory
pub fn find_fabric_home() -> std::io::Result<PathBuf> {
    // Check FABRIC_CONFIG_DIR environment variable first (new)
    if let Ok(val) = std::env::var(FABRIC_CONFIG_DIR_ENV) {
        if !val.is_empty() {
            let path = PathBuf::from(&val);
            debug!(path = %path.display(), "Using FABRIC_CONFIG_DIR");
            return Ok(path);
        }
    }

    // Check FABRIC_HOME environment variable
    if let Ok(val) = std::env::var("FABRIC_HOME") {
        if !val.is_empty() {
            let path = PathBuf::from(&val);
            debug!(path = %path.display(), "Using FABRIC_HOME");
            return Ok(path);
        }
    }

    // Default to ~/.fabric
    let mut home = dirs::home_dir().ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::NotFound, "Home directory not found")
    })?;
    home.push(".fabric");
    Ok(home)
}

/// Get the config file path, checking FABRIC_CONFIG env var first.
///
/// Returns the path to the config file to load. If `FABRIC_CONFIG` is set,
/// returns that path directly. Otherwise, returns `{fabric_home}/config.toml`.
pub fn get_config_path(fabric_home: &Path) -> PathBuf {
    // Check FABRIC_CONFIG environment variable
    if let Ok(val) = std::env::var(FABRIC_CONFIG_ENV) {
        if !val.is_empty() {
            let path = PathBuf::from(&val);
            debug!(path = %path.display(), "Using FABRIC_CONFIG");
            return path;
        }
    }

    fabric_home.join(CONFIG_FILE)
}

/// Load global configuration from disk.
pub async fn load_config(fabric_home: &Path) -> std::io::Result<ConfigToml> {
    let config_path = get_config_path(fabric_home);
    load_config_from_path(&config_path).await
}

/// Load configuration from a specific path.
///
/// Supports both TOML and JSONC formats based on file extension.
async fn load_config_from_path(config_path: &Path) -> std::io::Result<ConfigToml> {
    if !config_path.exists() {
        debug!(path = %config_path.display(), "Config file not found, using defaults");
        return Ok(ConfigToml::default());
    }

    debug!(path = %config_path.display(), "Loading config file");
    let content = tokio::fs::read_to_string(config_path).await?;
    let format = ConfigFormat::from_path(config_path);

    parse_config_content(&content, format).map_err(|e| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("Failed to parse {}: {e}", config_path.display()),
        )
    })
}

/// Load configuration synchronously.
pub fn load_config_sync(fabric_home: &Path) -> std::io::Result<ConfigToml> {
    let config_path = get_config_path(fabric_home);
    load_config_from_path_sync(&config_path)
}

/// Load configuration from a specific path synchronously.
///
/// Supports both TOML and JSONC formats based on file extension.
fn load_config_from_path_sync(config_path: &Path) -> std::io::Result<ConfigToml> {
    if !config_path.exists() {
        debug!(path = %config_path.display(), "Config file not found, using defaults");
        return Ok(ConfigToml::default());
    }

    debug!(path = %config_path.display(), "Loading config file");
    let content = std::fs::read_to_string(config_path)?;
    let format = ConfigFormat::from_path(config_path);

    parse_config_content(&content, format).map_err(|e| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("Failed to parse {}: {e}", config_path.display()),
        )
    })
}

/// Load merged configuration (global + project).
///
/// This is the main entry point for loading configuration with project-level
/// overrides. It:
/// 1. Loads the global config from `~/.fabric/config.toml`
/// 2. Discovers and loads project config (`.fabric/config.toml` or `fabric.toml`)
/// 3. Merges them with project taking precedence over global
///
/// # Arguments
/// * `fabric_home` - The global Fabric home directory
/// * `cwd` - Current working directory for project config discovery
///
/// # Returns
/// * `Ok((ConfigToml, Option<PathBuf>))` - Merged config and optional project config path
pub async fn load_merged_config(
    fabric_home: &Path,
    cwd: &Path,
) -> std::io::Result<(ConfigToml, Option<PathBuf>)> {
    // Load global config
    let global_config = load_config(fabric_home).await?;

    // Try to find and load project config
    let project_config_path = find_project_config(cwd);
    let project_config = if let Some(ref path) = project_config_path {
        match load_project_config_async(path).await {
            Ok(config) => Some(config),
            Err(e) => {
                debug!(path = %path.display(), error = %e, "Failed to load project config");
                None
            }
        }
    } else {
        None
    };

    // Merge configs
    let merged = merge_configs(global_config, project_config);

    Ok((merged, project_config_path))
}

/// Load merged configuration synchronously.
pub fn load_merged_config_sync(
    fabric_home: &Path,
    cwd: &Path,
) -> std::io::Result<(ConfigToml, Option<PathBuf>)> {
    // Load global config
    let global_config = load_config_sync(fabric_home)?;

    // Try to find and load project config
    let project_config_path = find_project_config(cwd);
    let project_config = if let Some(ref path) = project_config_path {
        match load_project_config(path) {
            Ok(config) => Some(config),
            Err(e) => {
                debug!(path = %path.display(), error = %e, "Failed to load project config");
                None
            }
        }
    } else {
        None
    };

    // Merge configs
    let merged = merge_configs(global_config, project_config);

    Ok((merged, project_config_path))
}

/// Ensure fabric home directory exists.
pub fn ensure_fabric_home(fabric_home: &Path) -> std::io::Result<()> {
    if !fabric_home.exists() {
        std::fs::create_dir_all(fabric_home)?;
    }
    Ok(())
}

/// Get the sessions directory.
pub fn sessions_dir(fabric_home: &Path) -> PathBuf {
    fabric_home.join("sessions")
}

/// Get the log directory.
pub fn log_dir(fabric_home: &Path) -> PathBuf {
    fabric_home.join("log")
}

/// Detected configuration format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigFormat {
    /// TOML format (.toml)
    Toml,
    /// JSON with comments (.json, .jsonc)
    JsonC,
}

impl ConfigFormat {
    /// Detect format from file extension.
    pub fn from_path(path: &Path) -> Self {
        match path.extension().and_then(|e| e.to_str()) {
            Some("json") | Some("jsonc") => Self::JsonC,
            _ => Self::Toml, // Default to TOML
        }
    }
}

/// Strip C-style and C++ style comments from JSON content.
///
/// Handles:
/// - Single-line comments: `// comment`
/// - Multi-line comments: `/* comment */`
/// - Preserves comments inside strings
pub fn strip_json_comments(input: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    let mut in_string = false;
    let mut escape_next = false;

    while let Some(c) = chars.next() {
        if escape_next {
            result.push(c);
            escape_next = false;
            continue;
        }

        if in_string {
            result.push(c);
            if c == '\\' {
                escape_next = true;
            } else if c == '"' {
                in_string = false;
            }
            continue;
        }

        match c {
            '"' => {
                in_string = true;
                result.push(c);
            }
            '/' => {
                match chars.peek() {
                    Some('/') => {
                        // Single-line comment - skip until newline
                        chars.next();
                        while let Some(&next) = chars.peek() {
                            if next == '\n' {
                                break;
                            }
                            chars.next();
                        }
                    }
                    Some('*') => {
                        // Multi-line comment - skip until */
                        chars.next();
                        let mut found_star = false;
                        while let Some(next) = chars.next() {
                            if found_star && next == '/' {
                                break;
                            }
                            found_star = next == '*';
                        }
                    }
                    _ => {
                        result.push(c);
                    }
                }
            }
            _ => {
                result.push(c);
            }
        }
    }

    result
}

/// Parse configuration content based on format.
pub fn parse_config_content(content: &str, format: ConfigFormat) -> std::io::Result<ConfigToml> {
    match format {
        ConfigFormat::Toml => toml::from_str(content).map_err(|e| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("Failed to parse TOML config: {e}"),
            )
        }),
        ConfigFormat::JsonC => {
            let stripped = strip_json_comments(content);
            serde_json::from_str(&stripped).map_err(|e| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!("Failed to parse JSON config: {e}"),
                )
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[tokio::test]
    async fn test_load_missing_config() {
        let temp_dir = TempDir::new().unwrap();
        let config = load_config(temp_dir.path()).await.unwrap();
        assert!(config.model.is_none());
    }

    #[tokio::test]
    async fn test_load_valid_config() {
        let temp_dir = TempDir::new().unwrap();
        let config_content = r#"
model = "gpt-4o"
model_provider = "openai"
approval_policy = "on-request"
"#;
        tokio::fs::write(temp_dir.path().join(CONFIG_FILE), config_content)
            .await
            .unwrap();

        let config = load_config(temp_dir.path()).await.unwrap();
        assert_eq!(config.model, Some("gpt-4o".to_string()));
    }

    #[tokio::test]
    async fn test_load_merged_config_global_only() {
        let temp_dir = TempDir::new().unwrap();
        let global_home = temp_dir.path().join("global");
        std::fs::create_dir_all(&global_home).unwrap();

        let project_dir = temp_dir.path().join("project");
        std::fs::create_dir_all(&project_dir).unwrap();

        // Write global config
        let global_config = r#"
model = "global-model"
model_provider = "global-provider"
"#;
        std::fs::write(global_home.join(CONFIG_FILE), global_config).unwrap();

        let (config, project_path) = load_merged_config(&global_home, &project_dir)
            .await
            .unwrap();

        assert_eq!(config.model, Some("global-model".to_string()));
        assert_eq!(config.model_provider, Some("global-provider".to_string()));
        assert!(project_path.is_none());
    }

    #[tokio::test]
    async fn test_load_merged_config_with_project() {
        let temp_dir = TempDir::new().unwrap();
        let global_home = temp_dir.path().join("global");
        std::fs::create_dir_all(&global_home).unwrap();

        let project_dir = temp_dir.path().join("project");
        let fabric_dir = project_dir.join(".fabric");
        std::fs::create_dir_all(&fabric_dir).unwrap();

        // Write global config
        let global_config = r#"
model = "global-model"
model_provider = "global-provider"
"#;
        std::fs::write(global_home.join(CONFIG_FILE), global_config).unwrap();

        // Write project config
        let project_config = r#"
model = "project-model"
"#;
        std::fs::write(fabric_dir.join(CONFIG_FILE), project_config).unwrap();

        let (config, project_path) = load_merged_config(&global_home, &project_dir)
            .await
            .unwrap();

        // Project model should override global
        assert_eq!(config.model, Some("project-model".to_string()));
        // Global provider should be preserved
        assert_eq!(config.model_provider, Some("global-provider".to_string()));
        assert!(project_path.is_some());
    }

    #[test]
    fn test_load_merged_config_sync() {
        let temp_dir = TempDir::new().unwrap();
        let global_home = temp_dir.path().join("global");
        std::fs::create_dir_all(&global_home).unwrap();

        let project_dir = temp_dir.path().join("project");
        std::fs::create_dir_all(&project_dir).unwrap();

        // Write global config
        let global_config = r#"
model = "sync-model"
"#;
        std::fs::write(global_home.join(CONFIG_FILE), global_config).unwrap();

        let (config, _) = load_merged_config_sync(&global_home, &project_dir).unwrap();
        assert_eq!(config.model, Some("sync-model".to_string()));
    }

    #[test]
    fn test_get_config_path_default() {
        // Clear any env vars that might interfere
        // SAFETY: This is test code running in a single-threaded test context.
        // No other threads are concurrently accessing this environment variable.
        unsafe {
            std::env::remove_var(FABRIC_CONFIG_ENV);
        }

        let fabric_home = PathBuf::from("/test/fabric");
        let path = get_config_path(&fabric_home);
        assert_eq!(path, fabric_home.join(CONFIG_FILE));
    }

    #[test]
    fn test_strip_json_comments_single_line() {
        let input = r#"{
            // This is a comment
            "model": "gpt-4o"
        }"#;
        let stripped = strip_json_comments(input);
        assert!(!stripped.contains("//"));
        assert!(stripped.contains("\"model\""));
    }

    #[test]
    fn test_strip_json_comments_multi_line() {
        let input = r#"{
            /* This is a
               multi-line comment */
            "model": "gpt-4o"
        }"#;
        let stripped = strip_json_comments(input);
        assert!(!stripped.contains("/*"));
        assert!(!stripped.contains("*/"));
        assert!(stripped.contains("\"model\""));
    }

    #[test]
    fn test_strip_json_comments_preserves_strings() {
        let input = r#"{
            "url": "https://example.com/path",
            "comment": "This // is not a comment"
        }"#;
        let stripped = strip_json_comments(input);
        assert!(stripped.contains("https://example.com/path"));
        assert!(stripped.contains("This // is not a comment"));
    }

    #[test]
    fn test_config_format_detection() {
        assert_eq!(
            ConfigFormat::from_path(Path::new("config.toml")),
            ConfigFormat::Toml
        );
        assert_eq!(
            ConfigFormat::from_path(Path::new("config.json")),
            ConfigFormat::JsonC
        );
        assert_eq!(
            ConfigFormat::from_path(Path::new("config.jsonc")),
            ConfigFormat::JsonC
        );
        assert_eq!(
            ConfigFormat::from_path(Path::new("config")),
            ConfigFormat::Toml
        );
    }

    #[test]
    fn test_parse_json_config() {
        let json_content = r#"{
            // OpenCode-style config with comments
            "model": "claude-3-opus",
            "model_provider": "anthropic"
        }"#;

        let config = parse_config_content(json_content, ConfigFormat::JsonC).unwrap();
        assert_eq!(config.model, Some("claude-3-opus".to_string()));
        assert_eq!(config.model_provider, Some("anthropic".to_string()));
    }

    #[tokio::test]
    async fn test_load_json_config() {
        let temp_dir = TempDir::new().unwrap();
        let config_content = r#"{
            // This is a JSONC config file
            "model": "gpt-4o",
            "model_provider": "openai"
        }"#;
        tokio::fs::write(temp_dir.path().join("config.json"), config_content)
            .await
            .unwrap();

        let config = load_config_from_path(&temp_dir.path().join("config.json"))
            .await
            .unwrap();
        assert_eq!(config.model, Some("gpt-4o".to_string()));
        assert_eq!(config.model_provider, Some("openai".to_string()));
    }
}
