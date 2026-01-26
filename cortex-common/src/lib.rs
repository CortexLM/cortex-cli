//! Common utilities shared across Cortex CLI crates.

pub mod approval_presets;
pub mod config_substitution;
pub mod dirs;
pub mod file_locking;
pub mod fuzzy_match;
pub mod http_client;
pub mod model_presets;
pub mod path_utils;
pub mod sanitize;

#[cfg(feature = "cli")]
pub mod config_override;

pub use approval_presets::*;
pub use config_substitution::{
    ConfigSubstitution, SubstitutionError, SubstitutionParseError, substitute_toml_string,
    substitute_toml_value,
};
pub use file_locking::{
    FileLockError, FileLockGuard, FileLockManager, FileLockResult, LockConfig, LockMode,
    acquire_lock, atomic_write, global_lock_manager, locked_read_modify_write, try_acquire_lock,
};
pub use http_client::create_default_client;
pub use model_presets::*;

#[cfg(feature = "cli")]
pub use config_override::{CliConfigOverrides, ConfigOverride};

#[cfg(test)]
mod tests;
