//! Collaboration mode types and presets.

use serde::{Deserialize, Serialize};

/// Reasoning effort level for model configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ReasoningEffort {
    /// Low reasoning effort - fast responses
    Low,
    /// Medium reasoning effort - balanced
    #[default]
    Medium,
    /// High reasoning effort - thorough analysis
    High,
}

impl std::fmt::Display for ReasoningEffort {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReasoningEffort::Low => write!(f, "low"),
            ReasoningEffort::Medium => write!(f, "medium"),
            ReasoningEffort::High => write!(f, "high"),
        }
    }
}

/// The kind of collaboration mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ModeKind {
    /// Plan mode: conversational planning before implementation
    Plan,
    /// Code mode: standard coding assistance
    #[default]
    Code,
    /// Pair programming mode: interactive collaboration
    PairProgramming,
    /// Execute mode: autonomous task execution
    Execute,
}

impl std::fmt::Display for ModeKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ModeKind::Plan => write!(f, "Plan"),
            ModeKind::Code => write!(f, "Code"),
            ModeKind::PairProgramming => write!(f, "Pair Programming"),
            ModeKind::Execute => write!(f, "Execute"),
        }
    }
}

/// A collaboration mode configuration.
///
/// This struct defines how the AI agent should behave during a session,
/// including the model to use, reasoning effort, and custom instructions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollaborationMode {
    /// The name of the collaboration mode
    pub name: String,
    /// The kind of mode
    pub kind: ModeKind,
    /// Optional specific model to use
    pub model: Option<String>,
    /// Optional reasoning effort level
    pub reasoning_effort: Option<ReasoningEffort>,
    /// Optional developer instructions to inject into the system prompt
    pub developer_instructions: Option<String>,
}

impl Default for CollaborationMode {
    fn default() -> Self {
        Self::code()
    }
}

// Include templates at compile time
const COLLABORATION_MODE_PLAN: &str = include_str!("../../templates/collaboration_mode/plan.md");
const COLLABORATION_MODE_CODE: &str = include_str!("../../templates/collaboration_mode/code.md");
const COLLABORATION_MODE_PAIR_PROGRAMMING: &str =
    include_str!("../../templates/collaboration_mode/pair_programming.md");
const COLLABORATION_MODE_EXECUTE: &str =
    include_str!("../../templates/collaboration_mode/execute.md");

impl CollaborationMode {
    /// Create a new collaboration mode with the given parameters.
    pub fn new(
        name: impl Into<String>,
        kind: ModeKind,
        model: Option<String>,
        reasoning_effort: Option<ReasoningEffort>,
        developer_instructions: Option<String>,
    ) -> Self {
        Self {
            name: name.into(),
            kind,
            model,
            reasoning_effort,
            developer_instructions,
        }
    }

    /// Create a Plan mode preset.
    ///
    /// Plan mode is conversational and focuses on understanding user intent
    /// before proposing a detailed implementation plan.
    pub fn plan() -> Self {
        Self {
            name: "Plan".to_string(),
            kind: ModeKind::Plan,
            model: None,
            reasoning_effort: Some(ReasoningEffort::High),
            developer_instructions: Some(COLLABORATION_MODE_PLAN.to_string()),
        }
    }

    /// Create a Code mode preset.
    ///
    /// Code mode is the standard coding assistance mode with balanced
    /// interaction and code generation.
    pub fn code() -> Self {
        Self {
            name: "Code".to_string(),
            kind: ModeKind::Code,
            model: None,
            reasoning_effort: None,
            developer_instructions: Some(COLLABORATION_MODE_CODE.to_string()),
        }
    }

    /// Create a Pair Programming mode preset.
    ///
    /// Pair programming mode treats the user as a collaborator,
    /// explaining reasoning step by step and checking for alignment.
    pub fn pair_programming() -> Self {
        Self {
            name: "Pair Programming".to_string(),
            kind: ModeKind::PairProgramming,
            model: None,
            reasoning_effort: Some(ReasoningEffort::Medium),
            developer_instructions: Some(COLLABORATION_MODE_PAIR_PROGRAMMING.to_string()),
        }
    }

    /// Create an Execute mode preset.
    ///
    /// Execute mode is for autonomous task execution where the agent
    /// works independently and reports progress.
    pub fn execute() -> Self {
        Self {
            name: "Execute".to_string(),
            kind: ModeKind::Execute,
            model: None,
            reasoning_effort: Some(ReasoningEffort::High),
            developer_instructions: Some(COLLABORATION_MODE_EXECUTE.to_string()),
        }
    }

    /// Get all builtin collaboration mode presets.
    pub fn builtin_presets() -> Vec<Self> {
        vec![
            Self::plan(),
            Self::code(),
            Self::pair_programming(),
            Self::execute(),
        ]
    }

    /// Get a preset by its kind.
    pub fn from_kind(kind: ModeKind) -> Self {
        match kind {
            ModeKind::Plan => Self::plan(),
            ModeKind::Code => Self::code(),
            ModeKind::PairProgramming => Self::pair_programming(),
            ModeKind::Execute => Self::execute(),
        }
    }

    /// Check if this mode has custom instructions.
    pub fn has_instructions(&self) -> bool {
        self.developer_instructions
            .as_ref()
            .map(|s| !s.is_empty())
            .unwrap_or(false)
    }

    /// Get the instructions for this mode, if any.
    pub fn instructions(&self) -> Option<&str> {
        self.developer_instructions.as_deref()
    }
}

/// A mask for partially updating a collaboration mode.
///
/// This is useful for applying overrides to a base mode configuration.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CollaborationModeMask {
    /// Optional name override
    pub name: Option<String>,
    /// Optional mode kind override
    pub mode: Option<ModeKind>,
    /// Optional model override
    pub model: Option<String>,
    /// Optional reasoning effort override (None = no change, Some(None) = clear, Some(Some(x)) = set to x)
    pub reasoning_effort: Option<Option<ReasoningEffort>>,
    /// Optional developer instructions override
    pub developer_instructions: Option<Option<String>>,
}

impl CollaborationModeMask {
    /// Create a new empty mask.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the name.
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Set the mode kind.
    pub fn with_mode(mut self, mode: ModeKind) -> Self {
        self.mode = Some(mode);
        self
    }

    /// Set the model.
    pub fn with_model(mut self, model: impl Into<String>) -> Self {
        self.model = Some(model.into());
        self
    }

    /// Set the reasoning effort.
    pub fn with_reasoning_effort(mut self, effort: ReasoningEffort) -> Self {
        self.reasoning_effort = Some(Some(effort));
        self
    }

    /// Clear the reasoning effort.
    pub fn clear_reasoning_effort(mut self) -> Self {
        self.reasoning_effort = Some(None);
        self
    }

    /// Set the developer instructions.
    pub fn with_instructions(mut self, instructions: impl Into<String>) -> Self {
        self.developer_instructions = Some(Some(instructions.into()));
        self
    }

    /// Clear the developer instructions.
    pub fn clear_instructions(mut self) -> Self {
        self.developer_instructions = Some(None);
        self
    }

    /// Apply this mask to a base collaboration mode.
    pub fn apply_to(&self, base: &mut CollaborationMode) {
        if let Some(ref name) = self.name {
            base.name = name.clone();
        }
        if let Some(mode) = self.mode {
            base.kind = mode;
        }
        if let Some(ref model) = self.model {
            base.model = Some(model.clone());
        }
        if let Some(ref effort) = self.reasoning_effort {
            base.reasoning_effort = *effort;
        }
        if let Some(ref instructions) = self.developer_instructions {
            base.developer_instructions = instructions.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mode_kind_display() {
        assert_eq!(ModeKind::Plan.to_string(), "Plan");
        assert_eq!(ModeKind::Code.to_string(), "Code");
        assert_eq!(ModeKind::PairProgramming.to_string(), "Pair Programming");
        assert_eq!(ModeKind::Execute.to_string(), "Execute");
    }

    #[test]
    fn test_reasoning_effort_display() {
        assert_eq!(ReasoningEffort::Low.to_string(), "low");
        assert_eq!(ReasoningEffort::Medium.to_string(), "medium");
        assert_eq!(ReasoningEffort::High.to_string(), "high");
    }

    #[test]
    fn test_plan_preset() {
        let mode = CollaborationMode::plan();
        assert_eq!(mode.name, "Plan");
        assert_eq!(mode.kind, ModeKind::Plan);
        assert_eq!(mode.reasoning_effort, Some(ReasoningEffort::High));
        assert!(mode.has_instructions());
    }

    #[test]
    fn test_code_preset() {
        let mode = CollaborationMode::code();
        assert_eq!(mode.name, "Code");
        assert_eq!(mode.kind, ModeKind::Code);
        assert_eq!(mode.reasoning_effort, None);
        assert!(mode.has_instructions());
    }

    #[test]
    fn test_pair_programming_preset() {
        let mode = CollaborationMode::pair_programming();
        assert_eq!(mode.name, "Pair Programming");
        assert_eq!(mode.kind, ModeKind::PairProgramming);
        assert_eq!(mode.reasoning_effort, Some(ReasoningEffort::Medium));
        assert!(mode.has_instructions());
    }

    #[test]
    fn test_execute_preset() {
        let mode = CollaborationMode::execute();
        assert_eq!(mode.name, "Execute");
        assert_eq!(mode.kind, ModeKind::Execute);
        assert_eq!(mode.reasoning_effort, Some(ReasoningEffort::High));
        assert!(mode.has_instructions());
    }

    #[test]
    fn test_builtin_presets() {
        let presets = CollaborationMode::builtin_presets();
        assert_eq!(presets.len(), 4);
        assert_eq!(presets[0].kind, ModeKind::Plan);
        assert_eq!(presets[1].kind, ModeKind::Code);
        assert_eq!(presets[2].kind, ModeKind::PairProgramming);
        assert_eq!(presets[3].kind, ModeKind::Execute);
    }

    #[test]
    fn test_from_kind() {
        assert_eq!(
            CollaborationMode::from_kind(ModeKind::Plan).kind,
            ModeKind::Plan
        );
        assert_eq!(
            CollaborationMode::from_kind(ModeKind::Code).kind,
            ModeKind::Code
        );
        assert_eq!(
            CollaborationMode::from_kind(ModeKind::PairProgramming).kind,
            ModeKind::PairProgramming
        );
        assert_eq!(
            CollaborationMode::from_kind(ModeKind::Execute).kind,
            ModeKind::Execute
        );
    }

    #[test]
    fn test_mask_apply() {
        let mut mode = CollaborationMode::code();
        let mask = CollaborationModeMask::new()
            .with_name("Custom Code")
            .with_reasoning_effort(ReasoningEffort::High);

        mask.apply_to(&mut mode);

        assert_eq!(mode.name, "Custom Code");
        assert_eq!(mode.reasoning_effort, Some(ReasoningEffort::High));
        // kind should remain unchanged
        assert_eq!(mode.kind, ModeKind::Code);
    }

    #[test]
    fn test_serde_roundtrip() {
        let mode = CollaborationMode::plan();
        let json = serde_json::to_string(&mode).unwrap();
        let parsed: CollaborationMode = serde_json::from_str(&json).unwrap();
        assert_eq!(mode.name, parsed.name);
        assert_eq!(mode.kind, parsed.kind);
    }
}
