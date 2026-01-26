//! Task tool handler - spawn and manage subagents for complex tasks.
//!
//! The Task tool enables delegation of work to specialized subagents that run
//! in isolated sessions. Each subagent type has different capabilities and
//! tool restrictions.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use serde_json::{Value, json};
use tokio::sync::mpsc;

use crate::agents::AgentRegistry;
use crate::client::ModelClient;
use crate::error::{CortexError, Result};
use crate::tools::context::ToolContext;
use crate::tools::registry::ToolRegistry;
use crate::tools::spec::{ToolDefinition, ToolHandler, ToolResult};

use super::subagent::{ProgressEvent, SubagentConfig, SubagentExecutor, SubagentType};

/// Task tool handler for spawning subagents.
pub struct TaskHandler {
    /// Subagent executor.
    executor: Arc<SubagentExecutor>,
    /// Working directory.
    working_dir: PathBuf,
}

impl TaskHandler {
    /// Create a new task handler.
    pub fn new(
        client: Arc<dyn ModelClient>,
        tools: Arc<ToolRegistry>,
        agent_registry: Arc<AgentRegistry>,
        default_model: impl Into<String>,
        working_dir: PathBuf,
    ) -> Self {
        let executor = Arc::new(SubagentExecutor::new(
            client,
            tools,
            agent_registry,
            default_model,
        ));

        Self {
            executor,
            working_dir,
        }
    }

    /// Create with a pre-configured executor.
    pub fn with_executor(executor: Arc<SubagentExecutor>, working_dir: PathBuf) -> Self {
        Self {
            executor,
            working_dir,
        }
    }

    /// Get the tool definition.
    pub fn definition() -> ToolDefinition {
        ToolDefinition::new("Task", Self::description(), Self::parameters())
    }

    /// Get detailed description.
    fn description() -> &'static str {
        r#"Spawn a specialized subagent to handle complex, multi-step tasks autonomously.

## When to Use
- Complex tasks requiring multiple operations
- Tasks that benefit from specialization (research, refactoring, testing)
- Parallel work on independent subtasks
- Tasks requiring different permission levels

## Available Subagent Types

| Type | Description | Can Modify Files |
|------|-------------|------------------|
| code | General coding - implements features, fixes bugs | ✅ Yes |
| research | Investigation - analyzes code, finds patterns | ❌ No |
| refactor | Code improvement - restructures, renames | ✅ Yes |
| test | Testing - writes and runs tests | ✅ Yes |
| documentation | Docs - creates README, API docs | ✅ Yes |
| security | Security audit - finds vulnerabilities | ✅ Limited |
| architect | Architecture - designs systems, plans | ❌ No |
| reviewer | Code review - finds bugs, suggests fixes | ❌ No |

## Session Management
- Each task creates a new session with a unique ID
- Sessions can be continued using `session_id` parameter
- Session state persists: turns, tool calls, tokens used
- Use continuation for iterative or multi-phase work

## Examples

### Basic Usage
```json
{
  "description": "Add user auth",
  "prompt": "Implement JWT-based authentication with login/logout endpoints",
  "subagent_type": "code"
}
```

### Research Task
```json
{
  "description": "Analyze DB queries",
  "prompt": "Find all database queries and identify potential N+1 problems",
  "subagent_type": "research"
}
```

### Continue Previous Task
```json
{
  "session_id": "sub_abc123",
  "prompt": "Now add password reset functionality"
}
```

### With Options
```json
{
  "description": "Refactor auth module",
  "prompt": "Extract authentication logic into a separate service",
  "subagent_type": "refactor",
  "max_iterations": 15,
  "timeout_seconds": 300,
  "context": "The codebase uses Express.js with TypeScript"
}
```

## Best Practices
1. Use specific, actionable prompts
2. Choose the right subagent type for the task
3. Provide context when helpful
4. Use continuation for complex multi-phase work
5. Review subagent results before proceeding"#
    }

    /// Get parameter schema.
    fn parameters() -> Value {
        json!({
            "type": "object",
            "properties": {
                "description": {
                    "type": "string",
                    "description": "A short (3-7 words) description of the task. Used for identification."
                },
                "prompt": {
                    "type": "string",
                    "description": "Detailed instructions for the subagent. Be specific about what should be done."
                },
                "subagent_type": {
                    "type": "string",
                    "description": "Type of subagent to use. Built-in types: code, research, refactor, test, documentation, security, architect, reviewer. You can also use a custom agent name defined in the AgentRegistry. Default: 'code'"
                },
                "session_id": {
                    "type": "string",
                    "description": "Session ID to continue a previous task. When provided, continues that session with the new prompt."
                },
                "max_iterations": {
                    "type": "integer",
                    "description": "Maximum number of tool call iterations. Default varies by subagent type (10-20)."
                },
                "timeout_seconds": {
                    "type": "integer",
                    "description": "Timeout in seconds for the entire task. Default: 600 (10 minutes)."
                },
                "context": {
                    "type": "string",
                    "description": "Additional context to provide to the subagent (e.g., tech stack, constraints)."
                },
                "model": {
                    "type": "string",
                    "description": "Override the model used by the subagent."
                }
            },
            "required": ["prompt"]
        })
    }

    /// Parse task parameters from arguments.
    fn parse_params(&self, arguments: Value) -> Result<TaskParams> {
        let prompt = arguments
            .get("prompt")
            .and_then(|p| p.as_str())
            .ok_or_else(|| CortexError::InvalidInput("prompt is required".into()))?
            .to_string();

        let description = arguments
            .get("description")
            .and_then(|d| d.as_str())
            .map(String::from)
            .unwrap_or_else(|| {
                // Generate description from prompt if not provided
                let words: Vec<&str> = prompt.split_whitespace().take(5).collect();
                words.join(" ")
            });

        let subagent_type = arguments
            .get("subagent_type")
            .and_then(|t| t.as_str())
            .map(SubagentType::from_str)
            .unwrap_or(SubagentType::Code);

        let session_id = arguments
            .get("session_id")
            .and_then(|s| s.as_str())
            .map(String::from);

        let max_iterations = arguments
            .get("max_iterations")
            .and_then(|n| n.as_u64())
            .map(|n| n as u32);

        let timeout_seconds = arguments
            .get("timeout_seconds")
            .and_then(|n| n.as_u64())
            .map(|n| n);

        let context = arguments
            .get("context")
            .and_then(|c| c.as_str())
            .map(String::from);

        let model = arguments
            .get("model")
            .and_then(|m| m.as_str())
            .map(String::from);

        Ok(TaskParams {
            description,
            prompt,
            subagent_type,
            session_id,
            max_iterations,
            timeout_seconds,
            context,
            model,
        })
    }

    /// Build subagent config from params.
    fn build_config(&self, params: TaskParams) -> SubagentConfig {
        let mut config = SubagentConfig::new(
            params.subagent_type,
            &params.description,
            &params.prompt,
            self.working_dir.clone(),
        );

        if let Some(session_id) = params.session_id {
            config = config.with_continue_session(session_id);
        }

        if let Some(max_iter) = params.max_iterations {
            config = config.with_max_iterations(max_iter);
        }

        if let Some(timeout) = params.timeout_seconds {
            config = config.with_timeout(Duration::from_secs(timeout));
        }

        if let Some(context) = params.context {
            config = config.with_context(context);
        }

        if let Some(model) = params.model {
            config = config.with_model(model);
        }

        config
    }
}

#[async_trait]
impl ToolHandler for TaskHandler {
    fn name(&self) -> &str {
        "Task"
    }

    async fn execute(&self, arguments: Value, _context: &ToolContext) -> Result<ToolResult> {
        // Parse parameters
        let params = match self.parse_params(arguments) {
            Ok(p) => p,
            Err(e) => return Ok(ToolResult::error(e.to_string())),
        };

        // Build config
        let config = self.build_config(params);

        // Create progress channel (for now we collect but don't stream)
        let (progress_tx, mut progress_rx) = mpsc::unbounded_channel::<ProgressEvent>();

        // Spawn progress collector
        let progress_collector = tokio::spawn(async move {
            let mut events: Vec<String> = Vec::new();
            while let Some(event) = progress_rx.recv().await {
                let message = event.to_message();
                events.push(message);
                if event.is_terminal() {
                    break;
                }
            }
            events
        });

        // Execute subagent
        let result = self.executor.execute(config, progress_tx).await;

        // Wait for progress collector
        let progress_messages = progress_collector.await.unwrap_or_default();

        // Format result
        match result {
            Ok(subagent_result) => {
                let output = subagent_result.to_tool_output();

                // Add progress log if verbose
                let mut full_output = output;
                if !progress_messages.is_empty() {
                    full_output.push_str("\n## Progress Log\n");
                    for msg in progress_messages.iter().take(20) {
                        full_output.push_str(&format!("• {}\n", msg));
                    }
                    if progress_messages.len() > 20 {
                        full_output.push_str(&format!(
                            "... and {} more events\n",
                            progress_messages.len() - 20
                        ));
                    }
                }

                if subagent_result.success {
                    Ok(ToolResult::success(full_output))
                } else {
                    Ok(ToolResult::error(full_output))
                }
            }
            Err(e) => Ok(ToolResult::error(format!("Task execution failed: {}", e))),
        }
    }
}

/// Parsed task parameters.
#[derive(Debug, Clone)]
struct TaskParams {
    description: String,
    prompt: String,
    subagent_type: SubagentType,
    session_id: Option<String>,
    max_iterations: Option<u32>,
    timeout_seconds: Option<u64>,
    context: Option<String>,
    model: Option<String>,
}

/// Create a standalone task handler with minimal dependencies (for registry integration).
/// This version uses a simpler execution path when the full executor isn't available.
pub struct SimpleTaskHandler;

impl SimpleTaskHandler {
    /// Create a new simple task handler.
    pub fn new() -> Self {
        Self
    }

    /// Get the tool definition.
    pub fn definition() -> ToolDefinition {
        TaskHandler::definition()
    }
}

impl Default for SimpleTaskHandler {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl ToolHandler for SimpleTaskHandler {
    fn name(&self) -> &str {
        "Task"
    }

    async fn execute(&self, arguments: Value, _context: &ToolContext) -> Result<ToolResult> {
        // Extract parameters
        let description = arguments
            .get("description")
            .and_then(|d| d.as_str())
            .unwrap_or("Subagent task");

        let prompt = arguments
            .get("prompt")
            .and_then(|p| p.as_str())
            .ok_or_else(|| CortexError::InvalidInput("prompt is required".into()))?;

        let subagent_type = arguments
            .get("subagent_type")
            .and_then(|t| t.as_str())
            .unwrap_or("code");

        let session_id = arguments.get("session_id").and_then(|s| s.as_str());

        // Generate a session ID for tracking
        let new_session_id = session_id.map(String::from).unwrap_or_else(|| {
            format!(
                "sub_{}",
                uuid::Uuid::new_v4()
                    .to_string()
                    .split('-')
                    .next()
                    .unwrap_or("unknown")
            )
        });

        // Build response with task metadata
        let output = format!(
            r#"## Task Delegated

**Session ID:** `{session_id}`
**Type:** {subagent_type}
**Description:** {description}

### Instructions
{prompt}

### Status
Task has been queued for execution by the orchestrator.

The orchestrator will:
1. Create a child session with the specified configuration
2. Execute the subagent with the provided instructions
3. Track tool calls and progress
4. Return results when complete

### To Continue This Task
Use the Task tool with:
```json
{{
  "session_id": "{session_id}",
  "prompt": "Your follow-up instructions"
}}
```

---
*Note: Full subagent execution requires orchestrator integration.*
*The orchestrator handles actual subagent spawning and execution.*"#,
            session_id = new_session_id,
            subagent_type = subagent_type,
            description = description,
            prompt = prompt
        );

        Ok(ToolResult::success(output))
    }
}

/// Tool for listing available subagent types.
pub struct ListSubagentsHandler {
    executor: Option<Arc<SubagentExecutor>>,
}

impl ListSubagentsHandler {
    /// Create a new handler.
    pub fn new() -> Self {
        Self { executor: None }
    }

    /// Create with executor for dynamic agent listing.
    pub fn with_executor(executor: Arc<SubagentExecutor>) -> Self {
        Self {
            executor: Some(executor),
        }
    }

    /// Get the tool definition.
    pub fn definition() -> ToolDefinition {
        ToolDefinition::new(
            "ListSubagents",
            "List available subagent types and their capabilities. Use this to understand what specialized agents are available for task delegation.",
            json!({
                "type": "object",
                "properties": {
                    "include_custom": {
                        "type": "boolean",
                        "description": "Include custom agents from the agent registry. Default: true"
                    }
                },
                "required": []
            }),
        )
    }
}

impl Default for ListSubagentsHandler {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl ToolHandler for ListSubagentsHandler {
    fn name(&self) -> &str {
        "ListSubagents"
    }

    async fn execute(&self, arguments: Value, _context: &ToolContext) -> Result<ToolResult> {
        let include_custom = arguments
            .get("include_custom")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);

        let mut output = String::from("# Available Subagent Types\n\n");

        // Built-in types
        output.push_str("## Built-in Subagents\n\n");
        output.push_str("| Type | Description | Modifies Files |\n");
        output.push_str("|------|-------------|----------------|\n");

        let builtin_types = [
            (
                "code",
                "General-purpose coding agent. Implements features, fixes bugs, writes code.",
                true,
            ),
            (
                "research",
                "Investigation agent. Analyzes code, finds patterns, gathers information.",
                false,
            ),
            (
                "refactor",
                "Code improvement agent. Restructures, renames, cleans up code.",
                true,
            ),
            (
                "test",
                "Testing agent. Writes unit tests, improves coverage, runs tests.",
                true,
            ),
            (
                "documentation",
                "Documentation agent. Creates README, API docs, inline comments.",
                true,
            ),
            (
                "security",
                "Security audit agent. Finds vulnerabilities, reviews access controls.",
                true,
            ),
            (
                "architect",
                "Architecture planning agent. Designs systems, plans refactors.",
                false,
            ),
            (
                "reviewer",
                "Code review agent. Finds bugs, suggests improvements.",
                false,
            ),
        ];

        for (name, desc, modifies) in builtin_types {
            let modify_icon = if modifies { "✅" } else { "❌" };
            output.push_str(&format!("| `{}` | {} | {} |\n", name, desc, modify_icon));
        }

        // Custom agents
        if include_custom && let Some(ref executor) = self.executor {
            let custom_agents = executor.custom_agents().await;
            if !custom_agents.is_empty() {
                output.push_str("\n## Custom Agents\n\n");
                output.push_str("| Name | Description | Source |\n");
                output.push_str("|------|-------------|--------|\n");

                for agent in custom_agents {
                    output.push_str(&format!(
                        "| `{}` | {} | {} |\n",
                        agent.metadata.name, agent.metadata.description, agent.source
                    ));
                }
            }
        }

        output.push_str("\n## Usage Example\n\n");
        output.push_str("```json\n");
        output.push_str("{\n");
        output.push_str("  \"description\": \"Your task description\",\n");
        output.push_str("  \"prompt\": \"Detailed instructions for the subagent\",\n");
        output.push_str("  \"subagent_type\": \"code\"\n");
        output.push_str("}\n");
        output.push_str("```\n");

        Ok(ToolResult::success(output))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_task_params_parsing() {
        let handler = TaskHandler::with_executor(
            Arc::new(SubagentExecutor::new(
                Arc::new(MockClient::new()),
                Arc::new(ToolRegistry::new()),
                Arc::new(AgentRegistry::new(&PathBuf::from("/tmp"), None)),
                "gpt-4o",
            )),
            PathBuf::from("/project"),
        );

        let args = json!({
            "description": "Test task",
            "prompt": "Do something useful",
            "subagent_type": "research",
            "max_iterations": 5
        });

        let params = handler.parse_params(args).unwrap();
        assert_eq!(params.description, "Test task");
        assert_eq!(params.subagent_type, SubagentType::Research);
        assert_eq!(params.max_iterations, Some(5));
    }

    #[test]
    fn test_description_generation() {
        let handler = TaskHandler::with_executor(
            Arc::new(SubagentExecutor::new(
                Arc::new(MockClient::new()),
                Arc::new(ToolRegistry::new()),
                Arc::new(AgentRegistry::new(&PathBuf::from("/tmp"), None)),
                "gpt-4o",
            )),
            PathBuf::from("/project"),
        );

        let args = json!({
            "prompt": "Analyze the database schema and identify potential improvements"
        });

        let params = handler.parse_params(args).unwrap();
        assert_eq!(params.description, "Analyze the database schema and");
    }

    #[tokio::test]
    async fn test_simple_task_handler() {
        let handler = SimpleTaskHandler::new();
        let context = ToolContext::new(PathBuf::from("/project"));

        let args = json!({
            "description": "Test task",
            "prompt": "Do something",
            "subagent_type": "research"
        });

        let result = handler.execute(args, &context).await.unwrap();
        assert!(result.success);
        assert!(result.output.contains("Session ID"));
        assert!(result.output.contains("research"));
    }

    #[tokio::test]
    async fn test_list_subagents_handler() {
        let handler = ListSubagentsHandler::new();
        let context = ToolContext::new(PathBuf::from("/project"));

        let result = handler.execute(json!({}), &context).await.unwrap();
        assert!(result.success);
        assert!(result.output.contains("code"));
        assert!(result.output.contains("research"));
        assert!(result.output.contains("refactor"));
    }

    // Mock client for testing
    struct MockClient {
        capabilities: crate::client::types::ModelCapabilities,
    }

    impl MockClient {
        fn new() -> Self {
            Self {
                capabilities: crate::client::types::ModelCapabilities::default(),
            }
        }
    }

    #[async_trait::async_trait]
    impl ModelClient for MockClient {
        fn model(&self) -> &str {
            "mock-model"
        }

        fn provider(&self) -> &str {
            "mock-provider"
        }

        fn capabilities(&self) -> &crate::client::types::ModelCapabilities {
            &self.capabilities
        }

        async fn complete(
            &self,
            _request: crate::client::types::CompletionRequest,
        ) -> crate::error::Result<crate::client::ResponseStream> {
            Err(crate::error::CortexError::Internal("Mock".into()))
        }

        async fn complete_sync(
            &self,
            _request: crate::client::types::CompletionRequest,
        ) -> crate::error::Result<crate::client::types::CompletionResponse> {
            Err(crate::error::CortexError::Internal("Mock".into()))
        }

        async fn validate_auth(&self) -> crate::error::Result<()> {
            Ok(())
        }
    }
}
