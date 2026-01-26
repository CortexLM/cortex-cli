//! Cross-platform application directories for Cortex CLI.
//!
//! Provides unified directory management following platform conventions:
//! - Linux: XDG Base Directory Specification (~/.config/cortex, ~/.local/share/cortex, ~/.cache/cortex)
//! - macOS: XDG-style for CLI tools (~/.config/cortex) - matches gh, aws, cargo behavior
//! - Windows: %APPDATA%\cortex

use std::path::PathBuf;

/// Application name for directory paths
pub const APP_NAME: &str = "cortex";

/// Legacy directory name (for migration)
pub const LEGACY_APP_NAME: &str = ".cortex";

/// Old Cortex directory name (for migration)
pub const cortex_LEGACY_NAME: &str = ".cortex";

/// Application directories structure
#[derive(Debug, Clone)]
pub struct AppDirs {
    /// Configuration directory (~/.config/cortex on Linux/macOS, %APPDATA%\cortex on Windows)
    pub config_dir: PathBuf,
    /// Data directory (~/.local/share/cortex on Linux/macOS, %APPDATA%\cortex on Windows)
    pub data_dir: PathBuf,
    /// Cache directory (~/.cache/cortex on Linux/macOS, %LOCALAPPDATA%\cortex on Windows)
    pub cache_dir: PathBuf,
    /// Legacy home directory (~/.cortex) for migration
    pub legacy_home: PathBuf,
    /// Old Cortex directory (~/.cortex) for migration
    pub cortex_legacy: PathBuf,
}

impl AppDirs {
    /// Get application directories, respecting environment variable overrides.
    ///
    /// Environment variables (in priority order):
    /// - `CORTEX_HOME`: Override all directories to this single path
    /// - `CORTEX_CONFIG_DIR`: Override config directory only
    /// - `CORTEX_DATA_DIR`: Override data directory only
    /// - `CORTEX_CACHE_DIR`: Override cache directory only
    pub fn new() -> Option<Self> {
        // Check for CORTEX_HOME override first
        if let Ok(home) = std::env::var("CORTEX_HOME") {
            let home = PathBuf::from(home);
            return Some(Self {
                config_dir: home.clone(),
                data_dir: home.clone(),
                cache_dir: home.clone(),
                legacy_home: dirs::home_dir()?.join(LEGACY_APP_NAME),
                cortex_legacy: dirs::home_dir()?.join(cortex_LEGACY_NAME),
            });
        }

        let home_dir = dirs::home_dir()?;

        // Platform-specific defaults
        #[cfg(target_os = "windows")]
        let (config_dir, data_dir, cache_dir) = {
            let appdata = dirs::config_dir()?; // %APPDATA%
            let local_appdata = dirs::cache_dir()?; // %LOCALAPPDATA%
            (
                appdata.join(APP_NAME),
                appdata.join(APP_NAME),
                local_appdata.join(APP_NAME),
            )
        };

        #[cfg(not(target_os = "windows"))]
        let (config_dir, data_dir, cache_dir) = {
            // XDG-style for both Linux and macOS (CLI convention)
            let xdg_config = std::env::var("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|_| home_dir.join(".config"));
            let xdg_data = std::env::var("XDG_DATA_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|_| home_dir.join(".local").join("share"));
            let xdg_cache = std::env::var("XDG_CACHE_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|_| home_dir.join(".cache"));
            (
                xdg_config.join(APP_NAME),
                xdg_data.join(APP_NAME),
                xdg_cache.join(APP_NAME),
            )
        };

        // Apply individual overrides
        let config_dir = std::env::var("CORTEX_CONFIG_DIR")
            .map(PathBuf::from)
            .unwrap_or(config_dir);
        let data_dir = std::env::var("CORTEX_DATA_DIR")
            .map(PathBuf::from)
            .unwrap_or(data_dir);
        let cache_dir = std::env::var("CORTEX_CACHE_DIR")
            .map(PathBuf::from)
            .unwrap_or(cache_dir);

        Some(Self {
            config_dir,
            data_dir,
            cache_dir,
            legacy_home: home_dir.join(LEGACY_APP_NAME),
            cortex_legacy: home_dir.join(cortex_LEGACY_NAME),
        })
    }

    /// Get the primary config file path (config.toml)
    pub fn config_file(&self) -> PathBuf {
        self.config_dir.join("config.toml")
    }

    /// Get the auth storage directory
    pub fn auth_dir(&self) -> PathBuf {
        self.data_dir.join("auth")
    }

    /// Get the sessions directory
    pub fn sessions_dir(&self) -> PathBuf {
        self.data_dir.join("sessions")
    }

    /// Get the agents directory
    pub fn agents_dir(&self) -> PathBuf {
        self.data_dir.join("agents")
    }

    /// Get the logs directory
    pub fn logs_dir(&self) -> PathBuf {
        self.cache_dir.join("logs")
    }

    /// Ensure all directories exist with proper permissions
    pub fn ensure_dirs(&self) -> std::io::Result<()> {
        for dir in [&self.config_dir, &self.data_dir, &self.cache_dir] {
            if !dir.exists() {
                std::fs::create_dir_all(dir)?;
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
                }
            }
        }
        Ok(())
    }

    /// Check if legacy directories exist and need migration
    pub fn has_legacy_data(&self) -> bool {
        self.legacy_home.exists() || self.cortex_legacy.exists()
    }

    /// Get the effective home directory (for backward compatibility)
    /// Prefers new XDG location, falls back to legacy if it exists
    pub fn effective_home(&self) -> PathBuf {
        if self.config_dir.exists() {
            self.config_dir.clone()
        } else if self.legacy_home.exists() {
            self.legacy_home.clone()
        } else if self.cortex_legacy.exists() {
            self.cortex_legacy.clone()
        } else {
            self.config_dir.clone()
        }
    }
}

impl Default for AppDirs {
    fn default() -> Self {
        Self::new().expect("Failed to determine application directories")
    }
}

/// Get application directories (convenience function)
pub fn get_app_dirs() -> Option<AppDirs> {
    AppDirs::new()
}

/// Get the effective home directory for the application
/// This is the main entry point for backward compatibility
pub fn get_cortex_home() -> Option<PathBuf> {
    let dirs = AppDirs::new()?;
    Some(dirs.effective_home())
}

/// Get the Cortex-specific temp directory.
///
/// Returns the platform-appropriate temp directory with a "Cortex" subdirectory:
/// - Windows: %TEMP%\Cortex or %LOCALAPPDATA%\Temp\Cortex
/// - Unix: /tmp/cortex or $TMPDIR/cortex
///
/// This directory is used for temporary files like patches, screenshots, etc.
pub fn get_cortex_temp_dir() -> PathBuf {
    let base_temp = get_system_temp_dir();
    #[cfg(target_os = "windows")]
    {
        base_temp.join("Cortex")
    }
    #[cfg(not(target_os = "windows"))]
    {
        base_temp.join("cortex")
    }
}

/// Get the system temp directory.
///
/// Returns the platform-appropriate temp directory:
/// - Windows: %TEMP% or %TMP% or C:\Windows\Temp
/// - Unix: $TMPDIR or /tmp
pub fn get_system_temp_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("TEMP")
            .or_else(|| std::env::var_os("TMP"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("C:\\Windows\\Temp"))
    }

    #[cfg(not(target_os = "windows"))]
    {
        std::env::var_os("TMPDIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/tmp"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_app_dirs_creation() {
        let dirs = AppDirs::new();
        assert!(dirs.is_some());
    }

    #[test]
    fn test_config_file_path() {
        let dirs = AppDirs::new().unwrap();
        assert!(dirs.config_file().ends_with("config.toml"));
    }

    #[test]
    fn test_env_override() {
        // SAFETY: This test runs in isolation and only modifies test-specific env vars
        unsafe {
            std::env::set_var("CORTEX_HOME", "/tmp/test-cortex");
        }
        let dirs = AppDirs::new().unwrap();
        assert_eq!(dirs.config_dir, PathBuf::from("/tmp/test-cortex"));
        unsafe {
            std::env::remove_var("CORTEX_HOME");
        }
    }
}
