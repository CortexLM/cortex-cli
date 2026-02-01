//! UI rendering hooks.

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::Result;
use super::types::{HookPriority, HookResult};

/// Input for ui.render hook.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiRenderInput {
    /// Session ID
    pub session_id: String,
    /// Component being rendered
    pub component: UiComponent,
    /// Current theme
    pub theme: String,
}

/// UI components that can be customized.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiComponent {
    /// Chat message
    ChatMessage { role: String, message_id: String },
    /// Tool output
    ToolOutput { tool: String, call_id: String },
    /// Status bar
    StatusBar,
    /// Input area
    InputArea,
    /// Header
    Header,
    /// Sidebar
    Sidebar,
}

/// Output for ui.render hook (mutable).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiRenderOutput {
    /// Custom styles to apply
    pub styles: HashMap<String, String>,
    /// Additional content to render
    pub extra_content: Option<String>,
    /// Widgets to add
    pub widgets: Vec<UiWidget>,
    /// Hook result
    pub result: HookResult,
}

impl UiRenderOutput {
    pub fn new() -> Self {
        Self {
            styles: HashMap::new(),
            extra_content: None,
            widgets: Vec::new(),
            result: HookResult::Continue,
        }
    }
}

impl Default for UiRenderOutput {
    fn default() -> Self {
        Self::new()
    }
}

/// Custom UI widgets.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UiWidget {
    /// Progress bar
    ProgressBar { value: f32, label: Option<String> },
    /// Status indicator
    StatusIndicator {
        status: String,
        color: Option<String>,
    },
    /// Button
    Button { label: String, action: String },
    /// Badge
    Badge { text: String, color: Option<String> },
    /// Custom widget
    Custom {
        widget_type: String,
        data: serde_json::Value,
    },
}

/// Handler for ui.render hook.
#[async_trait]
pub trait UiRenderHook: Send + Sync {
    fn priority(&self) -> HookPriority {
        HookPriority::default()
    }

    /// Get components this hook applies to (None = all).
    fn components(&self) -> Option<Vec<String>> {
        None
    }

    async fn execute(&self, input: &UiRenderInput, output: &mut UiRenderOutput) -> Result<()>;
}
