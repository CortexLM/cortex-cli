//! Thread manager for multi-thread conversation support.
//!
//! This module provides:
//! - Thread lifecycle management (create, fork, switch, close)
//! - Thread state tracking
//! - Event broadcasting for thread changes
//! - Global singleton access for runtime integration

mod state;
mod thread;

#[cfg(test)]
mod tests;

use once_cell::sync::OnceCell;
use std::sync::Arc;
use tokio::sync::RwLock;

pub use state::*;
pub use thread::*;

use crate::config::Config;

/// Global thread manager singleton.
static THREAD_MANAGER: OnceCell<Arc<ThreadManager>> = OnceCell::new();

/// Initialize the global thread manager.
///
/// This should be called once at application startup.
/// Returns an error if already initialized.
pub fn init_thread_manager(config: Config) -> crate::error::Result<()> {
    THREAD_MANAGER
        .set(Arc::new(ThreadManager::new(config)))
        .map_err(|_| crate::error::CortexError::invalid_input("ThreadManager already initialized"))
}

/// Get the global thread manager.
///
/// # Panics
/// Panics if the thread manager has not been initialized.
pub fn get_thread_manager() -> &'static Arc<ThreadManager> {
    THREAD_MANAGER
        .get()
        .expect("ThreadManager not initialized. Call init_thread_manager() first.")
}

/// Try to get the global thread manager.
///
/// Returns `None` if the thread manager has not been initialized.
pub fn try_get_thread_manager() -> Option<&'static Arc<ThreadManager>> {
    THREAD_MANAGER.get()
}

/// Check if the thread manager is initialized.
pub fn is_thread_manager_initialized() -> bool {
    THREAD_MANAGER.get().is_some()
}
