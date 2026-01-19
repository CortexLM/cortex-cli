//! Builders for interactive selection states.
//!
//! Each builder creates an `InteractiveState` configured for a specific command.

pub mod approval;
pub mod export;
pub mod files;
pub mod mcp;
pub mod model;
pub mod provider;
pub mod resume_picker;
pub mod scroll;
pub mod sessions;
pub mod settings;
pub mod temperature;
pub mod theme;

pub use approval::{build_approval_selector, build_log_level_selector};
pub use export::build_export_selector;
pub use files::{build_context_list, build_context_remove, build_file_browser};
pub use mcp::build_mcp_selector;
pub use model::build_model_selector;
pub use provider::build_provider_selector;
pub use resume_picker::build_resume_picker;
pub use scroll::build_scroll_selector;
pub use sessions::build_sessions_selector;
pub use settings::{SettingsSnapshot, build_settings_selector};
pub use temperature::build_temperature_selector;
pub use theme::build_theme_selector;
