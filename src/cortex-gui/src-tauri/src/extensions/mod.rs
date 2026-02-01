//! Cortex Desktop Extension System
//!
//! This module provides the extension management system for Cortex Desktop,
//! including loading, installing, enabling/disabling, and managing extensions.

pub mod api;
pub mod commands;
pub mod host;
pub mod marketplace;
pub mod state;
pub mod types;
pub mod utils;
pub mod vscode;

// Re-export all types for backwards compatibility
pub use types::{
    CommandContribution, EngineRequirements, Extension, ExtensionContributes, ExtensionManifest,
    ExtensionSource, ExtensionTheme, KeybindingContribution, LanguageContribution,
    MarketplaceExtension, PanelContribution, SettingsContribution, SettingsProperty,
    SnippetContribution, ThemeContribution,
};

// Re-export state types
pub use state::{ExtensionsManager, ExtensionsState};

// Re-export host
pub use host::ExtensionHost;

// Re-export all Tauri commands for registration in lib.rs
pub use api::{
    execute_extension_command, get_extension_commands, get_extension_keybindings,
    get_extension_languages, get_extension_panels, get_extension_settings, get_extension_snippets,
    get_extension_themes,
};

pub use commands::{
    disable_extension, enable_extension, get_enabled_extensions, get_extension, get_extensions,
    get_extensions_directory, install_extension_from_path, load_extensions,
    open_extensions_directory, preload_extensions, update_extension, validate_extension_manifest,
};

pub use marketplace::{get_featured_extensions, install_from_marketplace, search_marketplace};

pub use vscode::{
    vscode_execute_builtin_command, vscode_execute_command, vscode_get_command_palette_items,
};
