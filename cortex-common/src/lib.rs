#![allow(unused_imports)]
//! Common utilities shared across Cortex CLI crates.

pub mod ansi;
pub mod approval_presets;
pub mod config_substitution;
pub mod dirs;
pub mod file_locking;
pub mod fuzzy_match;
pub mod http_client;
pub mod model_presets;
pub mod path_utils;

#[cfg(feature = "cli")]
pub mod config_override;

pub use ansi::{
    colors as ansi_colors, maybe_color, maybe_color_stderr, should_colorize,
    should_colorize_stderr, strip_ansi_codes,
};
pub use approval_presets::*;
pub use config_substitution::{
    ConfigSubstitution, SubstitutionError, SubstitutionParseError, substitute_toml_string,
    substitute_toml_value,
};
pub use dirs::{AppDirs, get_app_dirs, get_cortex_home};
pub use file_locking::{
    FileLockError, FileLockGuard, FileLockManager, FileLockResult, LockConfig, LockMode,
    acquire_lock, atomic_write, global_lock_manager, locked_read_modify_write, try_acquire_lock,
};
pub use http_client::{
    DEFAULT_TIMEOUT, HEALTH_CHECK_TIMEOUT, STREAMING_TIMEOUT, USER_AGENT, create_blocking_client,
    create_blocking_client_with_timeout, create_client_builder, create_client_with_timeout,
    create_default_client, create_health_check_client, create_streaming_client,
};
pub use model_presets::*;
pub use path_utils::{
    PathError, PathResult, ensure_parent_dir, expand_home_path, normalize_path, validate_path_safe,
};

#[cfg(feature = "cli")]
pub use config_override::{CliConfigOverrides, ConfigOverride};

#[cfg(test)]
mod tests;
