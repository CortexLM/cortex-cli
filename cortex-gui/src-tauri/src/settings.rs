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

use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager};
use tracing::{info, warn};
use zeroize::Zeroize;

/// Current settings schema version for migration
const SETTINGS_VERSION: u32 = 2;

/// Keyring service name for secure settings
const KEYRING_SERVICE: &str = "Cortex-desktop";

/// Editor-related settings
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorSettings {
    pub font_family: String,
    pub font_size: u32,
    pub line_height: f32,
    pub tab_size: u32,
    pub insert_spaces: bool,
    pub word_wrap: String,
    pub line_numbers: String,
    pub minimap_enabled: bool,
    pub minimap_width: u32,
    pub bracket_pair_colorization: bool,
    pub auto_closing_brackets: String,
    pub auto_indent: bool,
    pub format_on_save: bool,
    pub format_on_paste: bool,
    pub cursor_style: String,
    pub cursor_blink: String,
    pub render_whitespace: String,
    pub scroll_beyond_last_line: bool,
    pub smooth_scrolling: bool,
    pub mouse_wheel_zoom: bool,
    pub linked_editing: bool,
    pub rename_on_type: bool,
    pub sticky_scroll_enabled: bool,
    pub folding_enabled: bool,
    pub show_folding_controls: String,
    pub guides_indentation: bool,
    pub guides_bracket_pairs: bool,
    pub highlight_active_indent_guide: bool,
}

impl Default for EditorSettings {
    fn default() -> Self {
        Self {
            font_family: "JetBrains Mono, Fira Code, Consolas, monospace".to_string(),
            font_size: 14,
            line_height: 1.5,
            tab_size: 2,
            insert_spaces: true,
            word_wrap: "off".to_string(),
            line_numbers: "on".to_string(),
            minimap_enabled: true,
            minimap_width: 100,
            bracket_pair_colorization: true,
            auto_closing_brackets: "always".to_string(),
            auto_indent: true,
            format_on_save: false,
            format_on_paste: false,
            cursor_style: "line".to_string(),
            cursor_blink: "blink".to_string(),
            render_whitespace: "selection".to_string(),
            scroll_beyond_last_line: true,
            smooth_scrolling: true,
            mouse_wheel_zoom: false,
            linked_editing: true,
            rename_on_type: false,
            sticky_scroll_enabled: false,
            folding_enabled: true,
            show_folding_controls: "mouseover".to_string(),
            guides_indentation: true,
            guides_bracket_pairs: true,
            highlight_active_indent_guide: true,
        }
    }
}

/// Theme and appearance settings
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemeSettings {
    pub theme: String,
    pub icon_theme: String,
    pub accent_color: String,
    pub ui_font_family: String,
    pub ui_font_size: u32,
    pub zoom_level: f32,
    pub sidebar_position: String,
    pub activity_bar_visible: bool,
    pub status_bar_visible: bool,
    pub tab_bar_visible: bool,
    pub breadcrumbs_enabled: bool,
}

impl Default for ThemeSettings {
    fn default() -> Self {
        Self {
            theme: "dark".to_string(),
            icon_theme: "default".to_string(),
            accent_color: "#6366f1".to_string(),
            ui_font_family: "Inter, system-ui, sans-serif".to_string(),
            ui_font_size: 13,
            zoom_level: 1.0,
            sidebar_position: "left".to_string(),
            activity_bar_visible: true,
            status_bar_visible: true,
            tab_bar_visible: true,
            breadcrumbs_enabled: true,
        }
    }
}

/// Terminal settings
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalSettings {
    pub shell_path: String,
    pub shell_args: Vec<String>,
    pub font_family: String,
    pub font_size: u32,
    pub line_height: f32,
    pub cursor_style: String,
    pub cursor_blink: bool,
    pub scrollback: u32,
    pub copy_on_selection: bool,
    pub env: HashMap<String, String>,
    pub cwd: String,
    pub integrated_gpu: bool,
    /// Enable automatic shell integration script injection for OSC 633 sequences
    #[serde(default = "default_shell_integration_enabled")]
    pub shell_integration_enabled: bool,
}

fn default_shell_integration_enabled() -> bool {
    true
}

impl Default for TerminalSettings {
    fn default() -> Self {
        let default_shell = if cfg!(windows) {
            "powershell.exe".to_string()
        } else if cfg!(target_os = "macos") {
            "/bin/zsh".to_string()
        } else {
            "/bin/bash".to_string()
        };

        Self {
            shell_path: default_shell,
            shell_args: vec![],
            font_family: "JetBrains Mono, Fira Code, Consolas, monospace".to_string(),
            font_size: 14,
            line_height: 1.2,
            cursor_style: "block".to_string(),
            cursor_blink: true,
            scrollback: 10000,
            copy_on_selection: false,
            env: HashMap::new(),
            cwd: String::new(),
            integrated_gpu: true,
            shell_integration_enabled: true,
        }
    }
}

/// AI completion settings (non-sensitive parts only)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AISettings {
    pub supermaven_enabled: bool,
    /// Whether API key is stored (actual key in keyring)
    #[serde(default)]
    pub has_supermaven_api_key: bool,
    pub copilot_enabled: bool,
    pub inline_suggest_enabled: bool,
    pub inline_suggest_show_toolbar: bool,
    pub default_provider: String,
    pub default_model: String,
}

impl Default for AISettings {
    fn default() -> Self {
        Self {
            supermaven_enabled: false,
            has_supermaven_api_key: false,
            copilot_enabled: false,
            inline_suggest_enabled: true,
            inline_suggest_show_toolbar: true,
            default_provider: "anthropic".to_string(),
            default_model: "claude-sonnet-4-20250514".to_string(),
        }
    }
}

/// Secure API key storage manager
pub struct SecureApiKeyStore;

impl SecureApiKeyStore {
    /// Get keyring entry for an API key
    fn get_entry(key_name: &str) -> Result<keyring::Entry, String> {
        keyring::Entry::new(KEYRING_SERVICE, key_name)
            .map_err(|e| format!("Failed to access keyring: {e}"))
    }

    /// Store an API key securely in the keyring
    pub fn set_api_key(key_name: &str, api_key: &str) -> Result<(), String> {
        let entry = Self::get_entry(key_name)?;
        entry
            .set_password(api_key)
            .map_err(|e| format!("Failed to store API key: {e}"))
    }

    /// Retrieve an API key from the keyring
    pub fn get_api_key(key_name: &str) -> Result<Option<SecretString>, String> {
        let entry = Self::get_entry(key_name)?;
        match entry.get_password() {
            Ok(key) => Ok(Some(SecretString::from(key))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(format!("Failed to retrieve API key: {e}")),
        }
    }

    /// Delete an API key from the keyring
    pub fn delete_api_key(key_name: &str) -> Result<bool, String> {
        let entry = Self::get_entry(key_name)?;
        match entry.delete_credential() {
            Ok(()) => Ok(true),
            Err(keyring::Error::NoEntry) => Ok(false),
            Err(e) => Err(format!("Failed to delete API key: {e}")),
        }
    }

    /// Check if an API key exists
    pub fn has_api_key(key_name: &str) -> Result<bool, String> {
        let entry = Self::get_entry(key_name)?;
        match entry.get_password() {
            Ok(_) => Ok(true),
            Err(keyring::Error::NoEntry) => Ok(false),
            Err(e) => Err(format!("Failed to check API key: {e}")),
        }
    }
}

/// Security and sandbox settings
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SecuritySettings {
    pub sandbox_mode: String,
    pub approval_mode: String,
    pub network_access: bool,
    pub trusted_workspaces: Vec<String>,
    pub telemetry_enabled: bool,
    pub crash_reports_enabled: bool,
}

impl Default for SecuritySettings {
    fn default() -> Self {
        Self {
            sandbox_mode: "workspace_write".to_string(),
            approval_mode: "auto".to_string(),
            network_access: true,
            trusted_workspaces: vec![],
            telemetry_enabled: false,
            crash_reports_enabled: false,
        }
    }
}

/// Debug settings
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DebugSettings {
    /// Enable hot reload during debug sessions (restart debuggee with updated code)
    #[serde(default = "default_hot_reload")]
    pub hot_reload: bool,
    /// Auto-prompt for hot reload when files change during debugging
    #[serde(default = "default_hot_reload_on_save")]
    pub hot_reload_on_save: bool,
    /// Inline values display in editor during debugging
    #[serde(default = "default_inline_values")]
    pub inline_values: bool,
}

fn default_hot_reload() -> bool {
    true
}

fn default_hot_reload_on_save() -> bool {
    false
}

fn default_inline_values() -> bool {
    true
}

impl Default for DebugSettings {
    fn default() -> Self {
        Self {
            hot_reload: true,
            hot_reload_on_save: false,
            inline_values: true,
        }
    }
}

/// Git settings
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitSettings {
    /// Command to run after a successful commit (e.g., "npm test", "git push")
    #[serde(default)]
    pub post_commit_command: String,
    /// Prune deleted remote-tracking branches when fetching
    #[serde(default)]
    pub prune_on_fetch: bool,
    /// Fetch all tags from remotes
    #[serde(default = "default_fetch_tags")]
    pub fetch_tags: bool,
    /// Push annotated tags when syncing/pushing
    #[serde(default)]
    pub follow_tags_when_sync: bool,
}

fn default_fetch_tags() -> bool {
    true
}

impl Default for GitSettings {
    fn default() -> Self {
        Self {
            post_commit_command: String::new(),
            prune_on_fetch: false,
            fetch_tags: true,
            follow_tags_when_sync: false,
        }
    }
}

/// HTTP Proxy settings (sensitive proxy auth stored in keyring)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HttpSettings {
    /// HTTP proxy URL (e.g., "http://proxy.example.com:8080")
    #[serde(default)]
    pub proxy: String,
    /// Whether to verify SSL certificates when using a proxy
    #[serde(default = "default_proxy_strict_ssl")]
    pub proxy_strict_ssl: bool,
    /// Whether proxy authorization is stored (actual value in keyring)
    #[serde(default)]
    pub has_proxy_authorization: bool,
    /// Proxy support mode: "off" = no proxy, "on" = always use proxy, "fallback" = use proxy only if direct fails
    #[serde(default = "default_proxy_support")]
    pub proxy_support: String,
}

fn default_proxy_strict_ssl() -> bool {
    true
}

fn default_proxy_support() -> String {
    "fallback".to_string()
}

impl Default for HttpSettings {
    fn default() -> Self {
        Self {
            proxy: String::new(),
            proxy_strict_ssl: true,
            has_proxy_authorization: false,
            proxy_support: "fallback".to_string(),
        }
    }
}

/// Explorer/file tree settings
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExplorerSettings {
    /// Compact folders that contain only a single subfolder
    #[serde(default = "default_compact_folders")]
    pub compact_folders: bool,
    /// Sort folders before files
    #[serde(default = "default_sort_folders_first")]
    pub sort_folders_first: bool,
    /// Sort order: "name" | "type" | "modified"
    #[serde(default = "default_sort_order")]
    pub sort_order: String,
    /// Auto-reveal active file in explorer
    #[serde(default)]
    pub auto_reveal: bool,
    /// Show hidden files (dotfiles)
    #[serde(default)]
    pub show_hidden: bool,
}

fn default_compact_folders() -> bool {
    true
}

fn default_sort_folders_first() -> bool {
    true
}

fn default_sort_order() -> String {
    "name".to_string()
}

impl Default for ExplorerSettings {
    fn default() -> Self {
        Self {
            compact_folders: true,
            sort_folders_first: true,
            sort_order: "name".to_string(),
            auto_reveal: false,
            show_hidden: false,
        }
    }
}

/// Zen mode settings (distraction-free mode)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZenModeSettings {
    /// Hide activity bar in zen mode
    #[serde(default = "default_true")]
    pub hide_activity_bar: bool,
    /// Hide status bar in zen mode
    #[serde(default = "default_true")]
    pub hide_status_bar: bool,
    /// Hide tabs in zen mode
    #[serde(default = "default_true")]
    pub hide_tabs: bool,
    /// Hide line numbers in zen mode
    #[serde(default)]
    pub hide_line_numbers: bool,
    /// Center layout in zen mode
    #[serde(default = "default_true")]
    pub center_layout: bool,
    /// Full screen in zen mode
    #[serde(default = "default_true")]
    pub full_screen: bool,
    /// Restore windows when exiting zen mode
    #[serde(default = "default_true")]
    pub restore: bool,
    /// Silent notifications in zen mode
    #[serde(default = "default_true")]
    pub silent_notifications: bool,
}

fn default_true() -> bool {
    true
}

impl Default for ZenModeSettings {
    fn default() -> Self {
        Self {
            hide_activity_bar: true,
            hide_status_bar: true,
            hide_tabs: true,
            hide_line_numbers: false,
            center_layout: true,
            full_screen: true,
            restore: true,
            silent_notifications: true,
        }
    }
}

/// Screencast mode settings (for presentations/recordings)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreencastModeSettings {
    /// Show keyboard shortcuts on screen
    #[serde(default = "default_true")]
    pub keyboard_shortcuts: bool,
    /// Show commands on screen
    #[serde(default = "default_true")]
    pub commands: bool,
    /// Keyboard overlay timeout in milliseconds
    #[serde(default = "default_keyboard_timeout")]
    pub keyboard_overlay_timeout: u32,
    /// Font size for screencast overlay
    #[serde(default = "default_screencast_font_size")]
    pub font_size: u32,
    /// Mouse indicator enabled
    #[serde(default = "default_true")]
    pub mouse_indicator: bool,
    /// Vertical offset from bottom (in pixels)
    #[serde(default = "default_vertical_offset")]
    pub vertical_offset: u32,
}

fn default_keyboard_timeout() -> u32 {
    800
}

fn default_screencast_font_size() -> u32 {
    28
}

fn default_vertical_offset() -> u32 {
    20
}

impl Default for ScreencastModeSettings {
    fn default() -> Self {
        Self {
            keyboard_shortcuts: true,
            commands: true,
            keyboard_overlay_timeout: 800,
            font_size: 28,
            mouse_indicator: true,
            vertical_offset: 20,
        }
    }
}

/// Search settings
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchSettings {
    /// Smart case - case insensitive unless uppercase is used
    #[serde(default = "default_true")]
    pub smart_case: bool,
    /// Preserve search case
    #[serde(default)]
    pub preserve_case: bool,
    /// Show line numbers in search results
    #[serde(default = "default_true")]
    pub show_line_numbers: bool,
    /// Use ignore files (.gitignore, .ignore)
    #[serde(default = "default_true")]
    pub use_ignore_files: bool,
    /// Use global ignore files
    #[serde(default = "default_true")]
    pub use_global_ignore_files: bool,
    /// Use parent ignore files
    #[serde(default = "default_true")]
    pub use_parent_ignore_files: bool,
    /// Max results to show
    #[serde(default = "default_max_results")]
    pub max_results: u32,
    /// Collapse results by default
    #[serde(default)]
    pub collapse_results: bool,
    /// Search on type (as you type)
    #[serde(default = "default_true")]
    pub search_on_type: bool,
    /// Delay before searching on type (ms)
    #[serde(default = "default_search_delay")]
    pub search_on_type_delay: u32,
}

fn default_max_results() -> u32 {
    20000
}

fn default_search_delay() -> u32 {
    300
}

impl Default for SearchSettings {
    fn default() -> Self {
        Self {
            smart_case: true,
            preserve_case: false,
            show_line_numbers: true,
            use_ignore_files: true,
            use_global_ignore_files: true,
            use_parent_ignore_files: true,
            max_results: 20000,
            collapse_results: false,
            search_on_type: true,
            search_on_type_delay: 300,
        }
    }
}

/// Command palette settings
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandPaletteSettings {
    /// Preserve input when reopening command palette
    #[serde(default)]
    pub preserve_input: bool,
    /// Show history in command palette
    #[serde(default = "default_true")]
    pub history: bool,
    /// History limit
    #[serde(default = "default_history_limit")]
    pub history_limit: u32,
    /// Mode to restore when reopening: "last" | "searchForFiles" | "searchForCommands"
    #[serde(default = "default_restore_mode")]
    pub restore_mode: String,
}

fn default_history_limit() -> u32 {
    50
}

fn default_restore_mode() -> String {
    "last".to_string()
}

impl Default for CommandPaletteSettings {
    fn default() -> Self {
        Self {
            preserve_input: false,
            history: true,
            history_limit: 50,
            restore_mode: "last".to_string(),
        }
    }
}

/// Workbench/window settings
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkbenchSettings {
    /// Open editors in new window or same window: "currentWindow" | "newWindow"
    #[serde(default = "default_open_editors_in")]
    pub open_editors_in: String,
    /// Startup editor: "welcomePage" | "none" | "newUntitledFile" | "readme"
    #[serde(default = "default_startup_editor")]
    pub startup_editor: String,
    /// Title bar style: "native" | "custom"
    #[serde(default = "default_title_bar_style")]
    pub title_bar_style: String,
    /// Window title template
    #[serde(default = "default_window_title")]
    pub window_title: String,
    /// Restore windows on startup: "none" | "folders" | "all"
    #[serde(default = "default_restore_windows")]
    pub restore_windows: String,
    /// Enable native tabs (macOS)
    #[serde(default)]
    pub native_tabs: bool,
    /// Enable editor tabs
    #[serde(default = "default_true")]
    pub editor_tabs: bool,
    /// Tab sizing mode: "fit" | "shrink" | "fixed"
    #[serde(default = "default_tab_sizing")]
    pub tab_sizing: String,
    /// Tab close button position: "left" | "right" | "off"
    #[serde(default = "default_tab_close_button")]
    pub tab_close_button: String,
}

fn default_open_editors_in() -> String {
    "currentWindow".to_string()
}

fn default_startup_editor() -> String {
    "welcomePage".to_string()
}

fn default_title_bar_style() -> String {
    "custom".to_string()
}

fn default_window_title() -> String {
    "${activeEditorShort}${separator}${rootName}".to_string()
}

fn default_restore_windows() -> String {
    "all".to_string()
}

fn default_tab_sizing() -> String {
    "fit".to_string()
}

fn default_tab_close_button() -> String {
    "right".to_string()
}

impl Default for WorkbenchSettings {
    fn default() -> Self {
        Self {
            open_editors_in: "currentWindow".to_string(),
            startup_editor: "welcomePage".to_string(),
            title_bar_style: "custom".to_string(),
            window_title: "${activeEditorShort}${separator}${rootName}".to_string(),
            restore_windows: "all".to_string(),
            native_tabs: false,
            editor_tabs: true,
            tab_sizing: "fit".to_string(),
            tab_close_button: "right".to_string(),
        }
    }
}

/// Extension settings (per-extension configuration)
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionSettingsMap {
    #[serde(flatten)]
    pub extensions: HashMap<String, serde_json::Value>,
}

/// Files and workspace settings
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilesSettings {
    pub auto_save: String,
    pub auto_save_delay: u32,
    pub hot_exit: String,
    pub default_language: String,
    pub trim_trailing_whitespace: bool,
    pub insert_final_newline: bool,
    pub trim_final_newlines: bool,
    pub exclude: HashMap<String, bool>,
    pub watch_exclude: HashMap<String, bool>,
    pub encoding: String,
    pub eol: String,
    #[serde(default = "default_confirm_drag_drop")]
    pub confirm_drag_and_drop: bool,
}

fn default_confirm_drag_drop() -> bool {
    true
}

impl Default for FilesSettings {
    fn default() -> Self {
        let mut exclude = HashMap::new();
        exclude.insert("**/.git".to_string(), true);
        exclude.insert("**/.svn".to_string(), true);
        exclude.insert("**/.hg".to_string(), true);
        exclude.insert("**/CVS".to_string(), true);
        exclude.insert("**/.DS_Store".to_string(), true);
        exclude.insert("**/node_modules".to_string(), true);
        exclude.insert("**/target".to_string(), true);

        // Default watcher exclude patterns - these directories generate many events
        // that are typically not useful for file watching
        let mut watch_exclude = HashMap::new();
        watch_exclude.insert("**/.git/objects/**".to_string(), true);
        watch_exclude.insert("**/.git/subtree-cache/**".to_string(), true);
        watch_exclude.insert("**/node_modules/**".to_string(), true);
        watch_exclude.insert("**/.hg/store/**".to_string(), true);
        watch_exclude.insert("**/target/**".to_string(), true);
        watch_exclude.insert("**/.venv/**".to_string(), true);
        watch_exclude.insert("**/venv/**".to_string(), true);
        watch_exclude.insert("**/__pycache__/**".to_string(), true);
        watch_exclude.insert("**/.pytest_cache/**".to_string(), true);
        watch_exclude.insert("**/dist/**".to_string(), true);
        watch_exclude.insert("**/build/**".to_string(), true);
        watch_exclude.insert("**/.next/**".to_string(), true);
        watch_exclude.insert("**/.nuxt/**".to_string(), true);
        watch_exclude.insert("**/.cache/**".to_string(), true);
        watch_exclude.insert("**/coverage/**".to_string(), true);

        Self {
            auto_save: "off".to_string(),
            auto_save_delay: 1000,
            hot_exit: "onExit".to_string(),
            default_language: String::new(),
            trim_trailing_whitespace: false,
            insert_final_newline: false,
            trim_final_newlines: false,
            exclude,
            watch_exclude,
            encoding: "utf8".to_string(),
            eol: "auto".to_string(),
            confirm_drag_and_drop: true,
        }
    }
}

/// Language-specific editor settings override
/// Allows partial overrides of EditorSettings per language (e.g., "[python]": { "tabSize": 4 })
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LanguageEditorOverride {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_family: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_size: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_height: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tab_size: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub insert_spaces: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub word_wrap: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_numbers: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub minimap_enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bracket_pair_colorization: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auto_closing_brackets: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auto_indent: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format_on_save: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format_on_paste: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cursor_style: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub render_whitespace: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guides_indentation: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guides_bracket_pairs: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub folding_enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sticky_scroll_enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub linked_editing: Option<bool>,
}

/// Main settings structure
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CortexSettings {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub editor: EditorSettings,
    #[serde(default)]
    pub theme: ThemeSettings,
    #[serde(default)]
    pub terminal: TerminalSettings,
    #[serde(default)]
    pub ai: AISettings,
    #[serde(default)]
    pub security: SecuritySettings,
    #[serde(default)]
    pub debug: DebugSettings,
    #[serde(default)]
    pub files: FilesSettings,
    #[serde(default)]
    pub git: GitSettings,
    #[serde(default)]
    pub http: HttpSettings,
    #[serde(default)]
    pub explorer: ExplorerSettings,
    #[serde(default)]
    pub zen_mode: ZenModeSettings,
    #[serde(default)]
    pub screencast_mode: ScreencastModeSettings,
    #[serde(default)]
    pub search: SearchSettings,
    #[serde(default)]
    pub command_palette: CommandPaletteSettings,
    #[serde(default)]
    pub workbench: WorkbenchSettings,
    #[serde(default)]
    pub extensions: ExtensionSettingsMap,
    #[serde(default)]
    pub vim_enabled: bool,
    /// Language-specific editor settings overrides
    /// Keys are language identifiers like "[python]", "[javascript]", "[rust]"
    #[serde(default)]
    pub language_overrides: HashMap<String, LanguageEditorOverride>,
}

impl Default for CortexSettings {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            editor: EditorSettings::default(),
            theme: ThemeSettings::default(),
            terminal: TerminalSettings::default(),
            ai: AISettings::default(),
            security: SecuritySettings::default(),
            debug: DebugSettings::default(),
            files: FilesSettings::default(),
            git: GitSettings::default(),
            http: HttpSettings::default(),
            explorer: ExplorerSettings::default(),
            zen_mode: ZenModeSettings::default(),
            screencast_mode: ScreencastModeSettings::default(),
            search: SearchSettings::default(),
            command_palette: CommandPaletteSettings::default(),
            workbench: WorkbenchSettings::default(),
            extensions: ExtensionSettingsMap::default(),
            vim_enabled: false,
            language_overrides: HashMap::new(),
        }
    }
}

impl CortexSettings {
    /// Migrate settings from older versions
    fn migrate(&mut self) {
        if self.version < SETTINGS_VERSION {
            info!(
                "Migrating settings from version {} to {}",
                self.version, SETTINGS_VERSION
            );

            // Migration from v1 to v2: Move API keys to keyring
            if self.version < 2 {
                // Check if we have API key flags but no keyring entries
                // This handles the case where settings file had plaintext keys
                self.ai.has_supermaven_api_key =
                    SecureApiKeyStore::has_api_key("supermaven_api_key").unwrap_or(false);
                self.http.has_proxy_authorization =
                    SecureApiKeyStore::has_api_key("proxy_authorization").unwrap_or(false);
            }

            self.version = SETTINGS_VERSION;
        }
    }
}

/// State wrapper for settings
#[derive(Clone)]
pub struct SettingsState(pub Arc<Mutex<CortexSettings>>);

impl SettingsState {
    pub fn new() -> Self {
        Self(Arc::new(Mutex::new(CortexSettings::default())))
    }
}

/// Get the settings file path
fn get_settings_path() -> Result<PathBuf, String> {
    let app_data = dirs::data_dir().ok_or("Could not find app data directory")?;
    let cortex_dir = app_data.join("Cortex");
    Ok(cortex_dir.join("settings.json"))
}

/// Ensure the settings directory exists
fn ensure_settings_dir() -> Result<PathBuf, String> {
    let app_data = dirs::data_dir().ok_or("Could not find app data directory")?;
    let cortex_dir = app_data.join("Cortex");

    if !cortex_dir.exists() {
        fs::create_dir_all(&cortex_dir)
            .map_err(|e| format!("Failed to create settings directory: {}", e))?;
    }

    Ok(cortex_dir)
}

/// Set restrictive file permissions (0600 on Unix)
fn set_file_permissions(path: &PathBuf) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = std::fs::Permissions::from_mode(0o600);
        std::fs::set_permissions(path, perms)
            .map_err(|e| format!("Failed to set file permissions: {}", e))?;
    }

    #[cfg(not(unix))]
    {
        let _ = path; // Suppress unused warning on Windows
    }

    Ok(())
}

/// Load settings from disk (internal async helper)
async fn load_settings_from_disk() -> Result<CortexSettings, String> {
    let settings_path = get_settings_path()?;

    if settings_path.exists() {
        let content = tokio::fs::read_to_string(&settings_path)
            .await
            .map_err(|e| format!("Failed to read settings file: {}", e))?;

        match serde_json::from_str::<CortexSettings>(&content) {
            Ok(mut loaded) => {
                loaded.migrate();

                // Update API key presence flags from keyring
                loaded.ai.has_supermaven_api_key =
                    SecureApiKeyStore::has_api_key("supermaven_api_key").unwrap_or(false);
                loaded.http.has_proxy_authorization =
                    SecureApiKeyStore::has_api_key("proxy_authorization").unwrap_or(false);

                Ok(loaded)
            }
            Err(e) => {
                warn!("Failed to parse settings, using defaults: {}", e);
                Ok(CortexSettings::default())
            }
        }
    } else {
        info!("No settings file found, using defaults");
        Ok(CortexSettings::default())
    }
}

/// Preload settings at startup (called from lib.rs setup)
pub async fn preload_settings(app: &AppHandle) -> Result<(), String> {
    let settings_state = app.state::<SettingsState>();
    let settings = load_settings_from_disk().await?;

    if let Ok(mut guard) = settings_state.0.lock() {
        *guard = settings;
    }

    info!("Settings preloaded");
    Ok(())
}

/// Load settings from disk
#[tauri::command]
pub async fn settings_load(app: AppHandle) -> Result<CortexSettings, String> {
    let settings_state = app.state::<SettingsState>();

    // Return cached settings if already preloaded
    {
        let guard = settings_state
            .0
            .lock()
            .map_err(|e| format!("Lock error: {}", e))?;
        // Check if settings are already loaded (version > 0 means initialized)
        if guard.version > 0 {
            return Ok(guard.clone());
        }
    }

    let settings_path = get_settings_path()?;

    let settings = if settings_path.exists() {
        let content = fs::read_to_string(&settings_path)
            .map_err(|e| format!("Failed to read settings file: {}", e))?;

        match serde_json::from_str::<CortexSettings>(&content) {
            Ok(mut loaded) => {
                loaded.migrate();

                // Update API key presence flags from keyring
                loaded.ai.has_supermaven_api_key =
                    SecureApiKeyStore::has_api_key("supermaven_api_key").unwrap_or(false);
                loaded.http.has_proxy_authorization =
                    SecureApiKeyStore::has_api_key("proxy_authorization").unwrap_or(false);

                loaded
            }
            Err(e) => {
                warn!("Failed to parse settings, using defaults: {}", e);
                CortexSettings::default()
            }
        }
    } else {
        info!("No settings file found, using defaults");
        CortexSettings::default()
    };

    // Update state
    if let Ok(mut guard) = settings_state.0.lock() {
        *guard = settings.clone();
    }

    Ok(settings)
}

/// Save settings to disk
#[tauri::command]
pub async fn settings_save(app: AppHandle, settings: CortexSettings) -> Result<(), String> {
    let settings_state = app.state::<SettingsState>();

    // Ensure directory exists
    ensure_settings_dir()?;
    let settings_path = get_settings_path()?;

    // Serialize with pretty printing
    let content = serde_json::to_string_pretty(&settings)
        .map_err(|e| format!("Failed to serialize settings: {}", e))?;

    // Write to file
    fs::write(&settings_path, content)
        .map_err(|e| format!("Failed to write settings file: {}", e))?;

    // Set restrictive permissions
    set_file_permissions(&settings_path)?;

    // Update state
    if let Ok(mut guard) = settings_state.0.lock() {
        *guard = settings;
    }

    info!("Settings saved to {:?}", settings_path);
    Ok(())
}

/// Get current settings from state
#[tauri::command]
pub async fn settings_get(app: AppHandle) -> Result<CortexSettings, String> {
    let settings_state = app.state::<SettingsState>();

    let settings = settings_state
        .0
        .lock()
        .map_err(|_| "Failed to acquire settings lock")?
        .clone();

    Ok(settings)
}

/// Update a specific section of settings
#[tauri::command]
pub async fn settings_update(
    app: AppHandle,
    section: String,
    value: serde_json::Value,
) -> Result<CortexSettings, String> {
    let settings_state = app.state::<SettingsState>();

    let mut settings = settings_state
        .0
        .lock()
        .map_err(|_| "Failed to acquire settings lock")?
        .clone();

    // Update the specific section
    match section.as_str() {
        "editor" => {
            settings.editor = serde_json::from_value(value)
                .map_err(|e| format!("Invalid editor settings: {}", e))?;
        }
        "theme" => {
            settings.theme = serde_json::from_value(value)
                .map_err(|e| format!("Invalid theme settings: {}", e))?;
        }
        "terminal" => {
            settings.terminal = serde_json::from_value(value)
                .map_err(|e| format!("Invalid terminal settings: {}", e))?;
        }
        "ai" => {
            settings.ai =
                serde_json::from_value(value).map_err(|e| format!("Invalid AI settings: {}", e))?;
        }
        "security" => {
            settings.security = serde_json::from_value(value)
                .map_err(|e| format!("Invalid security settings: {}", e))?;
        }
        "debug" => {
            settings.debug = serde_json::from_value(value)
                .map_err(|e| format!("Invalid debug settings: {}", e))?;
        }
        "files" => {
            settings.files = serde_json::from_value(value)
                .map_err(|e| format!("Invalid files settings: {}", e))?;
        }
        "http" => {
            settings.http = serde_json::from_value(value)
                .map_err(|e| format!("Invalid HTTP settings: {}", e))?;
        }
        "explorer" => {
            settings.explorer = serde_json::from_value(value)
                .map_err(|e| format!("Invalid explorer settings: {}", e))?;
        }
        "zenMode" => {
            settings.zen_mode = serde_json::from_value(value)
                .map_err(|e| format!("Invalid zen mode settings: {}", e))?;
        }
        "screencastMode" => {
            settings.screencast_mode = serde_json::from_value(value)
                .map_err(|e| format!("Invalid screencast mode settings: {}", e))?;
        }
        "search" => {
            settings.search = serde_json::from_value(value)
                .map_err(|e| format!("Invalid search settings: {}", e))?;
        }
        "commandPalette" => {
            settings.command_palette = serde_json::from_value(value)
                .map_err(|e| format!("Invalid command palette settings: {}", e))?;
        }
        "workbench" => {
            settings.workbench = serde_json::from_value(value)
                .map_err(|e| format!("Invalid workbench settings: {}", e))?;
        }
        "extensions" => {
            settings.extensions = serde_json::from_value(value)
                .map_err(|e| format!("Invalid extensions settings: {}", e))?;
        }
        "vimEnabled" => {
            settings.vim_enabled = value.as_bool().ok_or("vimEnabled must be a boolean")?;
        }
        "languageOverrides" => {
            settings.language_overrides = serde_json::from_value(value)
                .map_err(|e| format!("Invalid language overrides settings: {}", e))?;
        }
        _ => {
            // Handle language-specific settings like "[python]", "[javascript]", etc.
            if section.starts_with('[') && section.ends_with(']') {
                let language_override: LanguageEditorOverride = serde_json::from_value(value)
                    .map_err(|e| format!("Invalid language override for {}: {}", section, e))?;
                settings
                    .language_overrides
                    .insert(section, language_override);
            } else {
                return Err(format!("Unknown settings section: {}", section));
            }
        }
    }

    // Save and update state
    ensure_settings_dir()?;
    let settings_path = get_settings_path()?;

    let content = serde_json::to_string_pretty(&settings)
        .map_err(|e| format!("Failed to serialize settings: {}", e))?;

    fs::write(&settings_path, content)
        .map_err(|e| format!("Failed to write settings file: {}", e))?;

    set_file_permissions(&settings_path)?;

    if let Ok(mut guard) = settings_state.0.lock() {
        *guard = settings.clone();
    }

    Ok(settings)
}

/// Reset settings to defaults
#[tauri::command]
pub async fn settings_reset(app: AppHandle) -> Result<CortexSettings, String> {
    let default_settings = CortexSettings::default();
    settings_save(app, default_settings.clone()).await?;
    Ok(default_settings)
}

/// Reset a specific section to defaults
#[tauri::command]
pub async fn settings_reset_section(
    app: AppHandle,
    section: String,
) -> Result<CortexSettings, String> {
    let settings_state = app.state::<SettingsState>();

    let mut settings = settings_state
        .0
        .lock()
        .map_err(|_| "Failed to acquire settings lock")?
        .clone();

    match section.as_str() {
        "editor" => settings.editor = EditorSettings::default(),
        "theme" => settings.theme = ThemeSettings::default(),
        "terminal" => settings.terminal = TerminalSettings::default(),
        "ai" => settings.ai = AISettings::default(),
        "security" => settings.security = SecuritySettings::default(),
        "debug" => settings.debug = DebugSettings::default(),
        "files" => settings.files = FilesSettings::default(),
        "http" => settings.http = HttpSettings::default(),
        "explorer" => settings.explorer = ExplorerSettings::default(),
        "zenMode" => settings.zen_mode = ZenModeSettings::default(),
        "screencastMode" => settings.screencast_mode = ScreencastModeSettings::default(),
        "search" => settings.search = SearchSettings::default(),
        "commandPalette" => settings.command_palette = CommandPaletteSettings::default(),
        "workbench" => settings.workbench = WorkbenchSettings::default(),
        "extensions" => settings.extensions = ExtensionSettingsMap::default(),
        "vimEnabled" => settings.vim_enabled = false,
        "languageOverrides" => settings.language_overrides = HashMap::new(),
        _ => {
            // Handle language-specific settings like "[python]", "[javascript]", etc.
            if section.starts_with('[') && section.ends_with(']') {
                settings.language_overrides.remove(&section);
            } else {
                return Err(format!("Unknown settings section: {}", section));
            }
        }
    }

    settings_save(app, settings.clone()).await?;
    Ok(settings)
}

/// Get the settings file path
#[tauri::command]
pub async fn settings_get_path() -> Result<String, String> {
    get_settings_path().map(|p| p.to_string_lossy().to_string())
}

/// Export settings to a JSON string
#[tauri::command]
pub async fn settings_export(app: AppHandle) -> Result<String, String> {
    let settings = settings_get(app).await?;
    serde_json::to_string_pretty(&settings).map_err(|e| format!("Failed to export settings: {}", e))
}

/// Import settings from a JSON string
#[tauri::command]
pub async fn settings_import(app: AppHandle, json: String) -> Result<CortexSettings, String> {
    let mut settings: CortexSettings =
        serde_json::from_str(&json).map_err(|e| format!("Invalid settings JSON: {}", e))?;

    settings.migrate();
    settings_save(app, settings.clone()).await?;
    Ok(settings)
}

/// Get extension-specific settings
#[tauri::command]
pub async fn settings_get_extension(
    app: AppHandle,
    extension_id: String,
) -> Result<serde_json::Value, String> {
    let settings = settings_get(app).await?;
    Ok(settings
        .extensions
        .extensions
        .get(&extension_id)
        .cloned()
        .unwrap_or(serde_json::Value::Object(serde_json::Map::new())))
}

/// Set extension-specific settings
#[tauri::command]
pub async fn settings_set_extension(
    app: AppHandle,
    extension_id: String,
    value: serde_json::Value,
) -> Result<(), String> {
    let settings_state = app.state::<SettingsState>();

    let mut settings = settings_state
        .0
        .lock()
        .map_err(|_| "Failed to acquire settings lock")?
        .clone();

    settings.extensions.extensions.insert(extension_id, value);

    // Save
    ensure_settings_dir()?;
    let settings_path = get_settings_path()?;

    let content = serde_json::to_string_pretty(&settings)
        .map_err(|e| format!("Failed to serialize settings: {}", e))?;

    fs::write(&settings_path, content)
        .map_err(|e| format!("Failed to write settings file: {}", e))?;

    set_file_permissions(&settings_path)?;

    if let Ok(mut guard) = settings_state.0.lock() {
        *guard = settings;
    }

    Ok(())
}

// === Secure API key commands ===

/// Store an API key securely in the keyring
#[tauri::command]
pub async fn settings_set_api_key(
    app: AppHandle,
    key_name: String,
    api_key: String,
) -> Result<(), String> {
    SecureApiKeyStore::set_api_key(&key_name, &api_key)?;

    // Update settings to reflect that key exists
    let settings_state = app.state::<SettingsState>();
    if let Ok(mut settings) = settings_state.0.lock() {
        match key_name.as_str() {
            "supermaven_api_key" => settings.ai.has_supermaven_api_key = true,
            "proxy_authorization" => settings.http.has_proxy_authorization = true,
            _ => {}
        }
    }

    Ok(())
}

/// Get an API key from the keyring (returns redacted version for UI)
#[tauri::command]
pub async fn settings_get_api_key_exists(key_name: String) -> Result<bool, String> {
    SecureApiKeyStore::has_api_key(&key_name)
}

/// Delete an API key from the keyring
#[tauri::command]
pub async fn settings_delete_api_key(app: AppHandle, key_name: String) -> Result<bool, String> {
    let deleted = SecureApiKeyStore::delete_api_key(&key_name)?;

    // Update settings to reflect that key is gone
    if deleted {
        let settings_state = app.state::<SettingsState>();
        if let Ok(mut settings) = settings_state.0.lock() {
            match key_name.as_str() {
                "supermaven_api_key" => settings.ai.has_supermaven_api_key = false,
                "proxy_authorization" => settings.http.has_proxy_authorization = false,
                _ => {}
            }
        };
    }

    Ok(deleted)
}

/// Get API key for internal use (returns actual value as SecretString)
pub fn get_api_key_internal(key_name: &str) -> Option<SecretString> {
    SecureApiKeyStore::get_api_key(key_name).ok().flatten()
}

// ============================================================================
// Profiles Settings
// ============================================================================

/// Save user profiles (settings/workspaces/configurations)
///
/// This command persists user profiles to a local JSON file.
/// Profiles contain user settings, workspace configurations, and UI state.
#[tauri::command]
pub async fn profiles_save(
    app: AppHandle,
    profiles: String,
    active_id: Option<String>,
) -> Result<(), String> {
    let mut profiles_path = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("Failed to get config directory: {}", e))?;

    if !profiles_path.exists() {
        std::fs::create_dir_all(&profiles_path)
            .map_err(|e| format!("Failed to create config directory: {}", e))?;
    }

    profiles_path.push("profiles.json");

    // Write profiles data
    std::fs::write(&profiles_path, &profiles)
        .map_err(|e| format!("Failed to write profiles: {}", e))?;

    // Save active profile ID separately if provided
    if let Some(active) = active_id {
        let mut active_path = app
            .path()
            .app_config_dir()
            .map_err(|e| format!("Failed to get config directory: {}", e))?;
        active_path.push("active_profile.txt");
        std::fs::write(&active_path, &active)
            .map_err(|e| format!("Failed to write active profile: {}", e))?;
    }

    info!("Profiles saved to {:?}", profiles_path);
    Ok(())
}

/// Load user profiles
#[tauri::command]
pub async fn profiles_load(app: AppHandle) -> Result<(String, Option<String>), String> {
    let mut profiles_path = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("Failed to get config directory: {}", e))?;
    profiles_path.push("profiles.json");

    let profiles = if profiles_path.exists() {
        std::fs::read_to_string(&profiles_path)
            .map_err(|e| format!("Failed to read profiles: {}", e))?
    } else {
        "[]".to_string()
    };

    // Load active profile ID
    let mut active_path = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("Failed to get config directory: {}", e))?;
    active_path.push("active_profile.txt");

    let active_id = if active_path.exists() {
        Some(
            std::fs::read_to_string(&active_path)
                .map_err(|e| format!("Failed to read active profile: {}", e))?,
        )
    } else {
        None
    };

    Ok((profiles, active_id))
}
