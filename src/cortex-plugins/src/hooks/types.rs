//! Core hook types and enums.

use serde::{Deserialize, Serialize};

/// Hook priority - lower values run first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct HookPriority(pub i32);

impl Default for HookPriority {
    fn default() -> Self {
        Self(100)
    }
}

impl HookPriority {
    /// Highest priority (runs first)
    pub const HIGHEST: Self = Self(0);
    /// High priority
    pub const HIGH: Self = Self(25);
    /// Normal priority
    pub const NORMAL: Self = Self(100);
    /// Low priority
    pub const LOW: Self = Self(175);
    /// Lowest priority (runs last)
    pub const LOWEST: Self = Self(255);
}

/// Hook execution result.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub enum HookResult {
    /// Continue with normal execution
    #[default]
    Continue,
    /// Skip further hooks and continue
    Skip,
    /// Abort the operation
    Abort { reason: String },
    /// Replace the operation result
    Replace { result: serde_json::Value },
}
