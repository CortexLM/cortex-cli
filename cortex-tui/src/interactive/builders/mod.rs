//! Builders for interactive selection states.
//!
//! Each builder creates an `InteractiveState` configured for a specific command.

pub mod provider;
pub mod model;
pub mod files;
pub mod mcp;
pub mod sessions;
pub mod approval;
pub mod settings;
pub mod temperature;
pub mod export;
pub mod theme;
pub mod scroll;
pub mod resume_picker;

pub use provider::build_provider_selector;
pub use model::build_model_selector;
pub use files::{build_context_list, build_file_browser, build_context_remove};
pub use mcp::build_mcp_selector;
pub use sessions::build_sessions_selector;
pub use approval::{build_approval_selector, build_log_level_selector};
pub use settings::{build_settings_selector, SettingsSnapshot};
pub use temperature::build_temperature_selector;
pub use export::build_export_selector;
pub use theme::build_theme_selector;
pub use scroll::build_scroll_selector;
pub use resume_picker::build_resume_picker;
