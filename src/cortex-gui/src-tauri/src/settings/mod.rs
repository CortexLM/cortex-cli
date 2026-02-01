//! Settings storage and management for Cortex Desktop
//!
//! This module handles persistent settings storage in AppData/Cortex/settings.json,
//! including loading, saving, migration, and default values.
//!
//! Security features:
//! - Sensitive settings (API keys) stored in OS keychain
//! - Secure memory handling with secrecy crate
//! - File permissions enforcement (0600)
//! - Automatic zeroization of sensitive data
//!
//! ## Module Structure
//!
//! - `types`: Settings structs and their default implementations
//! - `secure_store`: Secure API key storage using OS keyring
//! - `storage`: File system operations for settings persistence
//! - `commands`: Tauri command handlers for settings operations
//! - `profiles`: User profiles management

// Submodules are public to expose Tauri command macro-generated symbols (__cmd__*)
pub mod commands;
pub mod profiles;
pub mod secure_store;
pub mod storage;
pub mod types;

/// Current settings schema version for migration
pub const SETTINGS_VERSION: u32 = 2;

/// Keyring service name for secure settings
pub const KEYRING_SERVICE: &str = "Cortex-desktop";

// Re-export types
pub use types::{
    AISettings, CommandPaletteSettings, CortexSettings, DebugSettings, EditorSettings,
    ExplorerSettings, ExtensionSettingsMap, FilesSettings, GitSettings, HttpSettings,
    LanguageEditorOverride, ScreencastModeSettings, SearchSettings, SecuritySettings,
    TerminalSettings, ThemeSettings, WorkbenchSettings, ZenModeSettings,
};

// Re-export secure store
pub use secure_store::{get_api_key_internal, SecureApiKeyStore};

// Re-export storage
pub use storage::{preload_settings, SettingsState};

// Re-export commands (for Tauri invoke_handler)
// We need to re-export both the functions and the Tauri-generated __cmd__ items
pub use commands::{
    settings_delete_api_key, settings_export, settings_get, settings_get_api_key_exists,
    settings_get_extension, settings_get_path, settings_import, settings_load, settings_reset,
    settings_reset_section, settings_save, settings_set_api_key, settings_set_extension,
    settings_update,
};

// Re-export Tauri command macro-generated items
pub use commands::{
    __cmd__settings_delete_api_key, __cmd__settings_export, __cmd__settings_get,
    __cmd__settings_get_api_key_exists, __cmd__settings_get_extension, __cmd__settings_get_path,
    __cmd__settings_import, __cmd__settings_load, __cmd__settings_reset,
    __cmd__settings_reset_section, __cmd__settings_save, __cmd__settings_set_api_key,
    __cmd__settings_set_extension, __cmd__settings_update,
};

// Re-export profiles commands
pub use profiles::{profiles_load, profiles_save};
pub use profiles::{__cmd__profiles_load, __cmd__profiles_save};
