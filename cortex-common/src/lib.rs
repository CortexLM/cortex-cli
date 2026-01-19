//! Common utilities shared across Cortex CLI crates.

pub mod approval_presets;
pub mod config_substitution;
pub mod file_locking;
pub mod fuzzy_match;
pub mod model_presets;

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
pub use model_presets::*;

#[cfg(feature = "cli")]
pub use config_override::{CliConfigOverrides, ConfigOverride};

#[cfg(test)]
mod tests;
