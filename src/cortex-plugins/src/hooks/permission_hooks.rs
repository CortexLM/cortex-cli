//! Permission request hooks.

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::Result;
use super::types::HookPriority;

/// Input for permission.ask hook.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionAskInput {
    /// Session ID
    pub session_id: String,
    /// Permission type
    pub permission: String,
    /// Resource being accessed
    pub resource: String,
    /// Reason for the permission request
    pub reason: Option<String>,
}

/// Output for permission.ask hook (mutable).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionAskOutput {
    /// Permission decision
    pub decision: PermissionDecision,
    /// Reason for the decision
    pub reason: Option<String>,
}

impl PermissionAskOutput {
    /// Create a new output that defers to the user.
    pub fn ask() -> Self {
        Self {
            decision: PermissionDecision::Ask,
            reason: None,
        }
    }
}

/// Permission decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PermissionDecision {
    /// Ask the user
    Ask,
    /// Automatically allow
    Allow,
    /// Automatically deny
    Deny,
}

/// Handler for permission.ask hook.
#[async_trait]
pub trait PermissionAskHook: Send + Sync {
    /// Get the priority of this hook.
    fn priority(&self) -> HookPriority {
        HookPriority::default()
    }

    /// Execute the hook.
    async fn execute(
        &self,
        input: &PermissionAskInput,
        output: &mut PermissionAskOutput,
    ) -> Result<()>;
}
