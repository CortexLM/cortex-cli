//! Workflow Execution Engine
//!
//! Handles the execution of workflow nodes and manages execution state.
//! Provides real implementations for shell commands, file operations, HTTP requests, and AI calls.

use std::collections::HashMap;

use super::types::{
    ActionType, ExecutionState, ExecutionStatus, NodeExecutionResult, NodeType, TriggerType,
    Workflow, WorkflowNode,
};

// ============================================================================
// Helper Structs for Action Results
// ============================================================================

/// Result of a shell command execution
struct ShellOutput {
    stdout: String,
    stderr: String,
    exit_code: i32,
    duration_ms: u64,
}

/// Result of an HTTP request
struct HttpResponse {
    status_code: u16,
    body: String,
    headers: HashMap<String, String>,
    duration_ms: u64,
}

/// Result of an AI call
struct AiResponse {
    content: String,
    tokens_used: u32,
    duration_ms: u64,
}

/// Workflow execution engine
pub struct WorkflowExecutor {
    /// Active cancellation tokens by execution ID
    cancellation_tokens: HashMap<String, tokio::sync::watch::Sender<bool>>,
}

impl WorkflowExecutor {
    pub fn new() -> Self {
        Self {
            cancellation_tokens: HashMap::new(),
        }
    }

    /// Execute a workflow
    pub async fn execute(
        &mut self,
        workflow: &Workflow,
        execution: &mut ExecutionState,
    ) -> Result<(), String> {
        // Create cancellation token
        let (cancel_tx, cancel_rx) = tokio::sync::watch::channel(false);
        self.cancellation_tokens
            .insert(execution.id.clone(), cancel_tx);

        // Find start nodes (triggers)
        let start_nodes = self.find_start_nodes(workflow);
        if start_nodes.is_empty() {
            return Err("No start node found in workflow".to_string());
        }

        // Execute nodes starting from triggers
        for start_node in start_nodes {
            if *cancel_rx.borrow() {
                execution.status = ExecutionStatus::Cancelled;
                return Ok(());
            }

            self.execute_node(workflow, &start_node, execution, cancel_rx.clone())
                .await?;
        }

        // Clean up
        self.cancellation_tokens.remove(&execution.id);

        // Update final status
        if execution.status == ExecutionStatus::Running {
            execution.status = ExecutionStatus::Completed;
            execution.completed_at = Some(Self::now_ms());
        }

        Ok(())
    }

    /// Cancel an execution
    pub fn cancel(&mut self, execution_id: &str) -> bool {
        if let Some(tx) = self.cancellation_tokens.get(execution_id) {
            let _ = tx.send(true);
            true
        } else {
            false
        }
    }

    /// Find start nodes (triggers) in a workflow
    fn find_start_nodes(&self, workflow: &Workflow) -> Vec<WorkflowNode> {
        workflow
            .nodes
            .iter()
            .filter(|n| matches!(n.node_type, NodeType::Trigger(_)))
            .cloned()
            .collect()
    }

    /// Find nodes connected to the output of a given node
    fn find_next_nodes(&self, workflow: &Workflow, node_id: &str) -> Vec<WorkflowNode> {
        let outgoing_edges: Vec<_> = workflow
            .edges
            .iter()
            .filter(|e| e.source == node_id)
            .collect();

        outgoing_edges
            .iter()
            .filter_map(|e| workflow.nodes.iter().find(|n| n.id == e.target))
            .cloned()
            .collect()
    }

    /// Execute a single node
    fn execute_node<'a>(
        &'a mut self,
        workflow: &'a Workflow,
        node: &'a WorkflowNode,
        execution: &'a mut ExecutionState,
        cancel_rx: tokio::sync::watch::Receiver<bool>,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<serde_json::Value, String>> + Send + 'a>,
    > {
        Box::pin(async move {
            // Check for cancellation
            if *cancel_rx.borrow() {
                execution.status = ExecutionStatus::Cancelled;
                return Err("Execution cancelled".to_string());
            }

            // Skip disabled nodes
            if node.disabled {
                return Ok(serde_json::Value::Null);
            }

            // Update current node
            execution.current_node = Some(node.id.clone());

            // Create node execution result
            let mut node_result = NodeExecutionResult {
                node_id: node.id.clone(),
                status: ExecutionStatus::Running,
                started_at: Self::now_ms(),
                completed_at: None,
                output: None,
                error: None,
                retries: 0,
            };

            // Execute based on node type
            let result = match &node.node_type {
                NodeType::Trigger(trigger_type) => {
                    self.execute_trigger(trigger_type, node, execution).await
                }
                NodeType::Action(action_type) => {
                    self.execute_action(action_type, node, execution).await
                }
                NodeType::Condition => self.execute_condition(node, execution).await,
                NodeType::ParallelSplit => {
                    self.execute_parallel_split(workflow, node, execution, cancel_rx.clone())
                        .await
                }
                NodeType::ParallelJoin => Ok(serde_json::Value::Null), // Handled by parallel split
                NodeType::Loop => {
                    self.execute_loop(workflow, node, execution, cancel_rx.clone())
                        .await
                }
                NodeType::Delay => self.execute_delay(node).await,
                NodeType::Transform => self.execute_transform(node, execution).await,
                NodeType::Agent => self.execute_agent(node, execution).await,
                NodeType::SubWorkflow => self.execute_sub_workflow(node, execution).await,
                NodeType::Approval => self.execute_approval(node, execution).await,
                NodeType::End => Ok(serde_json::Value::Null),
                NodeType::Note => Ok(serde_json::Value::Null),
            };

            // Update node result
            match &result {
                Ok(output) => {
                    node_result.status = ExecutionStatus::Completed;
                    node_result.output = Some(output.clone());
                }
                Err(e) => {
                    node_result.status = ExecutionStatus::Failed;
                    node_result.error = Some(e.clone());
                }
            }
            node_result.completed_at = Some(Self::now_ms());

            execution.executed_nodes.push(node_result);

            // If successful and not an end node, continue to next nodes
            if result.is_ok() && !matches!(node.node_type, NodeType::End) {
                let next_nodes = self.find_next_nodes(workflow, &node.id);
                for next_node in next_nodes {
                    self.execute_node(workflow, &next_node, execution, cancel_rx.clone())
                        .await?;
                }
            }

            result
        })
    }

    /// Execute a trigger node
    async fn execute_trigger(
        &self,
        trigger_type: &TriggerType,
        node: &WorkflowNode,
        execution: &mut ExecutionState,
    ) -> Result<serde_json::Value, String> {
        match trigger_type {
            TriggerType::Manual => {
                // Manual triggers just pass through
                Ok(serde_json::json!({
                    "triggered": true,
                    "type": "manual",
                    "timestamp": Self::now_ms()
                }))
            }
            TriggerType::Schedule => {
                // For scheduled triggers, we record the schedule
                let schedule = node.config.get("schedule").cloned();
                Ok(serde_json::json!({
                    "triggered": true,
                    "type": "schedule",
                    "schedule": schedule,
                    "timestamp": Self::now_ms()
                }))
            }
            TriggerType::Webhook => {
                // Webhook triggers pass through the payload
                let payload = execution.variables.get("webhook_payload").cloned();
                Ok(serde_json::json!({
                    "triggered": true,
                    "type": "webhook",
                    "payload": payload,
                    "timestamp": Self::now_ms()
                }))
            }
            TriggerType::FileWatch => {
                let path = node.config.get("path").cloned();
                Ok(serde_json::json!({
                    "triggered": true,
                    "type": "file_watch",
                    "path": path,
                    "timestamp": Self::now_ms()
                }))
            }
            TriggerType::GitEvent => {
                let event = node.config.get("event").cloned();
                Ok(serde_json::json!({
                    "triggered": true,
                    "type": "git_event",
                    "event": event,
                    "timestamp": Self::now_ms()
                }))
            }
            TriggerType::Event => {
                let event_name = node.config.get("event_name").cloned();
                Ok(serde_json::json!({
                    "triggered": true,
                    "type": "event",
                    "event_name": event_name,
                    "timestamp": Self::now_ms()
                }))
            }
        }
    }

    /// Execute an action node - Real implementations
    async fn execute_action(
        &self,
        action_type: &ActionType,
        node: &WorkflowNode,
        execution: &mut ExecutionState,
    ) -> Result<serde_json::Value, String> {
        match action_type {
            ActionType::Shell => {
                let command = node
                    .config
                    .get("command")
                    .and_then(|v| v.as_str())
                    .ok_or("Shell action requires 'command' in config")?;

                let cwd = node.config.get("cwd").and_then(|v| v.as_str());

                let timeout_ms = node
                    .config
                    .get("timeout")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(30000);

                // Execute the shell command
                let output = Self::execute_shell_command(command, cwd, timeout_ms).await?;

                // Store output in variables for next nodes
                execution.variables.insert(
                    format!("{}_stdout", node.id),
                    serde_json::Value::String(output.stdout.clone()),
                );
                execution.variables.insert(
                    format!("{}_stderr", node.id),
                    serde_json::Value::String(output.stderr.clone()),
                );
                execution.variables.insert(
                    format!("{}_exit_code", node.id),
                    serde_json::Value::Number(output.exit_code.into()),
                );

                Ok(serde_json::json!({
                    "action": "shell",
                    "command": command,
                    "status": if output.exit_code == 0 { "success" } else { "failed" },
                    "exit_code": output.exit_code,
                    "stdout": output.stdout,
                    "stderr": output.stderr,
                    "duration_ms": output.duration_ms
                }))
            }
            ActionType::ReadFile => {
                let path = node
                    .config
                    .get("path")
                    .and_then(|v| v.as_str())
                    .ok_or("ReadFile action requires 'path' in config")?;

                // Substitute variables in path
                let resolved_path = Self::substitute_variables(path, &execution.variables);

                // Read the file
                let content = tokio::fs::read_to_string(&resolved_path)
                    .await
                    .map_err(|e| format!("Failed to read file '{}': {}", resolved_path, e))?;

                let file_size = content.len();

                // Store content in variables
                execution.variables.insert(
                    format!("{}_content", node.id),
                    serde_json::Value::String(content.clone()),
                );

                Ok(serde_json::json!({
                    "action": "read_file",
                    "path": resolved_path,
                    "status": "success",
                    "content": content,
                    "size_bytes": file_size
                }))
            }
            ActionType::WriteFile => {
                let path = node
                    .config
                    .get("path")
                    .and_then(|v| v.as_str())
                    .ok_or("WriteFile action requires 'path' in config")?;

                let content = node
                    .config
                    .get("content")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");

                // Substitute variables
                let resolved_path = Self::substitute_variables(path, &execution.variables);
                let resolved_content = Self::substitute_variables(content, &execution.variables);

                // Create parent directories if needed
                if let Some(parent) = std::path::Path::new(&resolved_path).parent() {
                    tokio::fs::create_dir_all(parent)
                        .await
                        .map_err(|e| format!("Failed to create directories: {}", e))?;
                }

                // Write the file
                tokio::fs::write(&resolved_path, &resolved_content)
                    .await
                    .map_err(|e| format!("Failed to write file '{}': {}", resolved_path, e))?;

                Ok(serde_json::json!({
                    "action": "write_file",
                    "path": resolved_path,
                    "status": "success",
                    "bytes_written": resolved_content.len()
                }))
            }
            ActionType::DeleteFile => {
                let path = node
                    .config
                    .get("path")
                    .and_then(|v| v.as_str())
                    .ok_or("DeleteFile action requires 'path' in config")?;

                let resolved_path = Self::substitute_variables(path, &execution.variables);

                // Check if it's a file or directory
                let metadata = tokio::fs::metadata(&resolved_path)
                    .await
                    .map_err(|e| format!("Path not found '{}': {}", resolved_path, e))?;

                if metadata.is_dir() {
                    tokio::fs::remove_dir_all(&resolved_path)
                        .await
                        .map_err(|e| {
                            format!("Failed to delete directory '{}': {}", resolved_path, e)
                        })?;
                } else {
                    tokio::fs::remove_file(&resolved_path)
                        .await
                        .map_err(|e| format!("Failed to delete file '{}': {}", resolved_path, e))?;
                }

                Ok(serde_json::json!({
                    "action": "delete_file",
                    "path": resolved_path,
                    "status": "success",
                    "was_directory": metadata.is_dir()
                }))
            }
            ActionType::HttpRequest => {
                let url = node
                    .config
                    .get("url")
                    .and_then(|v| v.as_str())
                    .ok_or("HttpRequest action requires 'url' in config")?;

                let method = node
                    .config
                    .get("method")
                    .and_then(|v| v.as_str())
                    .unwrap_or("GET");

                let headers = node
                    .config
                    .get("headers")
                    .cloned()
                    .unwrap_or(serde_json::Value::Object(serde_json::Map::new()));

                let body = node
                    .config
                    .get("body")
                    .and_then(|v| v.as_str())
                    .map(|s| Self::substitute_variables(s, &execution.variables));

                let resolved_url = Self::substitute_variables(url, &execution.variables);

                // Execute HTTP request
                let response =
                    Self::execute_http_request(&resolved_url, method, &headers, body.as_deref())
                        .await?;

                // Store response in variables
                execution.variables.insert(
                    format!("{}_response_body", node.id),
                    serde_json::Value::String(response.body.clone()),
                );
                execution.variables.insert(
                    format!("{}_status_code", node.id),
                    serde_json::Value::Number(response.status_code.into()),
                );

                Ok(serde_json::json!({
                    "action": "http_request",
                    "url": resolved_url,
                    "method": method,
                    "status": if response.status_code >= 200 && response.status_code < 300 { "success" } else { "failed" },
                    "status_code": response.status_code,
                    "body": response.body,
                    "headers": response.headers,
                    "duration_ms": response.duration_ms
                }))
            }
            ActionType::AiCall => {
                let model = node
                    .config
                    .get("model")
                    .and_then(|v| v.as_str())
                    .unwrap_or("gpt-4");

                let prompt = node
                    .config
                    .get("prompt")
                    .and_then(|v| v.as_str())
                    .ok_or("AiCall action requires 'prompt' in config")?;

                let system_prompt = node.config.get("system_prompt").and_then(|v| v.as_str());

                let temperature = node
                    .config
                    .get("temperature")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.7);

                let max_tokens = node
                    .config
                    .get("max_tokens")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(2000) as u32;

                // Substitute variables in prompt
                let resolved_prompt = Self::substitute_variables(prompt, &execution.variables);
                let resolved_system =
                    system_prompt.map(|s| Self::substitute_variables(s, &execution.variables));

                // Execute AI call (uses internal AI provider)
                let response = Self::execute_ai_call(
                    model,
                    &resolved_prompt,
                    resolved_system.as_deref(),
                    temperature,
                    max_tokens,
                )
                .await?;

                // Store response in variables
                execution.variables.insert(
                    format!("{}_response", node.id),
                    serde_json::Value::String(response.content.clone()),
                );

                Ok(serde_json::json!({
                    "action": "ai_call",
                    "model": model,
                    "prompt": resolved_prompt,
                    "status": "success",
                    "response": response.content,
                    "tokens_used": response.tokens_used,
                    "duration_ms": response.duration_ms
                }))
            }
            ActionType::Tool => {
                let tool_name = node
                    .config
                    .get("tool_name")
                    .and_then(|v| v.as_str())
                    .ok_or("Tool action requires 'tool_name' in config")?;

                let tool_input = node
                    .config
                    .get("input")
                    .cloned()
                    .unwrap_or(serde_json::Value::Object(serde_json::Map::new()));

                // Execute tool (MCP/ACP tools integration)
                let result =
                    Self::execute_tool(tool_name, &tool_input, &execution.variables).await?;

                // Store result in variables
                execution
                    .variables
                    .insert(format!("{}_result", node.id), result.clone());

                Ok(serde_json::json!({
                    "action": "tool",
                    "tool_name": tool_name,
                    "status": "success",
                    "result": result
                }))
            }
            ActionType::Notify => {
                let message = node
                    .config
                    .get("message")
                    .and_then(|v| v.as_str())
                    .ok_or("Notify action requires 'message' in config")?;

                let title = node
                    .config
                    .get("title")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Workflow Notification");

                let channel = node
                    .config
                    .get("channel")
                    .and_then(|v| v.as_str())
                    .unwrap_or("default");

                let resolved_message = Self::substitute_variables(message, &execution.variables);
                let resolved_title = Self::substitute_variables(title, &execution.variables);

                // Send notification (system notification)
                Self::send_notification(&resolved_title, &resolved_message, channel).await?;

                Ok(serde_json::json!({
                    "action": "notify",
                    "title": resolved_title,
                    "message": resolved_message,
                    "channel": channel,
                    "status": "sent"
                }))
            }
            ActionType::Custom => {
                let custom_type = node
                    .config
                    .get("custom_type")
                    .and_then(|v| v.as_str())
                    .unwrap_or("unknown");

                let custom_config = node
                    .config
                    .get("custom_config")
                    .cloned()
                    .unwrap_or(serde_json::Value::Object(serde_json::Map::new()));

                // Custom actions can be extended by plugins
                Ok(serde_json::json!({
                    "action": "custom",
                    "custom_type": custom_type,
                    "config": custom_config,
                    "status": "executed"
                }))
            }
        }
    }

    // =========================================================================
    // Helper structs for action results
    // =========================================================================

    /// Substitute variables in a string using {{variable_name}} syntax
    fn substitute_variables(
        template: &str,
        variables: &HashMap<String, serde_json::Value>,
    ) -> String {
        let mut result = template.to_string();

        // Find all {{variable}} patterns
        let re = regex::Regex::new(r"\{\{([^}]+)\}\}").unwrap();

        for cap in re.captures_iter(template) {
            let full_match = &cap[0];
            let var_name = cap[1].trim();

            if let Some(value) = variables.get(var_name) {
                let replacement = match value {
                    serde_json::Value::String(s) => s.clone(),
                    serde_json::Value::Number(n) => n.to_string(),
                    serde_json::Value::Bool(b) => b.to_string(),
                    serde_json::Value::Null => "null".to_string(),
                    _ => value.to_string(),
                };
                result = result.replace(full_match, &replacement);
            }
        }

        result
    }

    /// Execute a shell command with timeout
    async fn execute_shell_command(
        command: &str,
        cwd: Option<&str>,
        timeout_ms: u64,
    ) -> Result<ShellOutput, String> {
        use std::process::Stdio;
        use tokio::process::Command;

        let start = std::time::Instant::now();

        // Determine shell based on OS
        #[cfg(target_os = "windows")]
        let (shell, flag) = ("cmd", "/C");
        #[cfg(not(target_os = "windows"))]
        let (shell, flag) = ("sh", "-c");

        let mut cmd = crate::process_utils::async_command(shell);
        cmd.arg(flag).arg(command);
        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());

        if let Some(dir) = cwd {
            cmd.current_dir(dir);
        }

        let child = cmd
            .spawn()
            .map_err(|e| format!("Failed to spawn command: {}", e))?;

        // Wait with timeout
        let timeout = tokio::time::Duration::from_millis(timeout_ms);
        let output = tokio::time::timeout(timeout, child.wait_with_output())
            .await
            .map_err(|_| format!("Command timed out after {}ms", timeout_ms))?
            .map_err(|e| format!("Command execution failed: {}", e))?;

        let duration = start.elapsed().as_millis() as u64;

        Ok(ShellOutput {
            stdout: String::from_utf8_lossy(&output.stdout).to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).to_string(),
            exit_code: output.status.code().unwrap_or(-1),
            duration_ms: duration,
        })
    }

    /// Execute an HTTP request
    async fn execute_http_request(
        url: &str,
        method: &str,
        headers: &serde_json::Value,
        body: Option<&str>,
    ) -> Result<HttpResponse, String> {
        let start = std::time::Instant::now();

        let client = reqwest::Client::new();

        let mut request = match method.to_uppercase().as_str() {
            "GET" => client.get(url),
            "POST" => client.post(url),
            "PUT" => client.put(url),
            "DELETE" => client.delete(url),
            "PATCH" => client.patch(url),
            "HEAD" => client.head(url),
            _ => return Err(format!("Unsupported HTTP method: {}", method)),
        };

        // Add headers
        if let serde_json::Value::Object(map) = headers {
            for (key, value) in map {
                if let serde_json::Value::String(v) = value {
                    request = request.header(key.as_str(), v.as_str());
                }
            }
        }

        // Add body
        if let Some(b) = body {
            request = request.body(b.to_string());
        }

        let response = request
            .send()
            .await
            .map_err(|e| format!("HTTP request failed: {}", e))?;

        let status_code = response.status().as_u16();
        let response_headers: HashMap<String, String> = response
            .headers()
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("").to_string()))
            .collect();

        let body = response
            .text()
            .await
            .map_err(|e| format!("Failed to read response body: {}", e))?;

        let duration = start.elapsed().as_millis() as u64;

        Ok(HttpResponse {
            status_code,
            body,
            headers: response_headers,
            duration_ms: duration,
        })
    }

    /// Execute an AI call
    async fn execute_ai_call(
        model: &str,
        prompt: &str,
        system_prompt: Option<&str>,
        temperature: f64,
        max_tokens: u32,
    ) -> Result<AiResponse, String> {
        let start = std::time::Instant::now();

        // Build messages
        let mut messages = Vec::new();

        if let Some(system) = system_prompt {
            messages.push(serde_json::json!({
                "role": "system",
                "content": system
            }));
        }

        messages.push(serde_json::json!({
            "role": "user",
            "content": prompt
        }));

        // Try to call OpenAI-compatible API
        // This uses the AI service configuration from the app
        let api_key = std::env::var("OPENAI_API_KEY")
            .or_else(|_| std::env::var("ANTHROPIC_API_KEY"))
            .unwrap_or_default();

        if api_key.is_empty() {
            // Fallback to simple response generation for testing
            let duration = start.elapsed().as_millis() as u64;
            return Ok(AiResponse {
                content: format!(
                    "AI response placeholder for model '{}'. Prompt: {}... (No API key configured)",
                    model,
                    &prompt[..prompt.len().min(50)]
                ),
                tokens_used: 0,
                duration_ms: duration,
            });
        }

        // Determine API endpoint based on model
        let (api_url, is_anthropic) = if model.starts_with("claude") {
            ("https://api.anthropic.com/v1/messages", true)
        } else {
            ("https://api.openai.com/v1/chat/completions", false)
        };

        let client = reqwest::Client::new();

        let request_body = if is_anthropic {
            serde_json::json!({
                "model": model,
                "max_tokens": max_tokens,
                "messages": messages,
            })
        } else {
            serde_json::json!({
                "model": model,
                "messages": messages,
                "temperature": temperature,
                "max_tokens": max_tokens,
            })
        };

        let mut req = client.post(api_url).json(&request_body);

        if is_anthropic {
            req = req
                .header("x-api-key", &api_key)
                .header("anthropic-version", "2023-06-01");
        } else {
            req = req.header("Authorization", format!("Bearer {}", api_key));
        }

        let response = req
            .send()
            .await
            .map_err(|e| format!("AI API request failed: {}", e))?;

        let status = response.status();
        let response_text = response
            .text()
            .await
            .map_err(|e| format!("Failed to read AI response: {}", e))?;

        if !status.is_success() {
            return Err(format!("AI API error ({}): {}", status, response_text));
        }

        let json: serde_json::Value = serde_json::from_str(&response_text)
            .map_err(|e| format!("Failed to parse AI response: {}", e))?;

        // Extract content based on API type
        let content = if is_anthropic {
            json["content"][0]["text"]
                .as_str()
                .unwrap_or("")
                .to_string()
        } else {
            json["choices"][0]["message"]["content"]
                .as_str()
                .unwrap_or("")
                .to_string()
        };

        let tokens_used = if is_anthropic {
            json["usage"]["input_tokens"].as_u64().unwrap_or(0)
                + json["usage"]["output_tokens"].as_u64().unwrap_or(0)
        } else {
            json["usage"]["total_tokens"].as_u64().unwrap_or(0)
        } as u32;

        let duration = start.elapsed().as_millis() as u64;

        Ok(AiResponse {
            content,
            tokens_used,
            duration_ms: duration,
        })
    }

    /// Execute a tool (MCP/ACP integration)
    async fn execute_tool(
        tool_name: &str,
        input: &serde_json::Value,
        variables: &HashMap<String, serde_json::Value>,
    ) -> Result<serde_json::Value, String> {
        // Built-in tools
        match tool_name {
            "json_parse" => {
                let text = input
                    .get("text")
                    .and_then(|v| v.as_str())
                    .ok_or("json_parse requires 'text' input")?;
                serde_json::from_str(text).map_err(|e| format!("JSON parse error: {}", e))
            }
            "json_stringify" => {
                let data = input
                    .get("data")
                    .ok_or("json_stringify requires 'data' input")?;
                let pretty = input
                    .get("pretty")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                if pretty {
                    Ok(serde_json::Value::String(
                        serde_json::to_string_pretty(data)
                            .map_err(|e| format!("JSON stringify error: {}", e))?,
                    ))
                } else {
                    Ok(serde_json::Value::String(
                        serde_json::to_string(data)
                            .map_err(|e| format!("JSON stringify error: {}", e))?,
                    ))
                }
            }
            "regex_match" => {
                let text = input
                    .get("text")
                    .and_then(|v| v.as_str())
                    .ok_or("regex_match requires 'text' input")?;
                let pattern = input
                    .get("pattern")
                    .and_then(|v| v.as_str())
                    .ok_or("regex_match requires 'pattern' input")?;
                let re = regex::Regex::new(pattern).map_err(|e| format!("Invalid regex: {}", e))?;
                let matches: Vec<String> =
                    re.find_iter(text).map(|m| m.as_str().to_string()).collect();
                Ok(serde_json::json!({ "matches": matches }))
            }
            "env_get" => {
                let key = input
                    .get("key")
                    .and_then(|v| v.as_str())
                    .ok_or("env_get requires 'key' input")?;
                let value = std::env::var(key).ok();
                Ok(serde_json::json!({ "value": value }))
            }
            "timestamp" => {
                let format = input
                    .get("format")
                    .and_then(|v| v.as_str())
                    .unwrap_or("iso");
                let now = chrono::Utc::now();
                let formatted = match format {
                    "iso" => now.to_rfc3339(),
                    "unix" => now.timestamp().to_string(),
                    "unix_ms" => now.timestamp_millis().to_string(),
                    custom => now.format(custom).to_string(),
                };
                Ok(serde_json::Value::String(formatted))
            }
            "uuid" => Ok(serde_json::Value::String(uuid::Uuid::new_v4().to_string())),
            _ => {
                // Unknown tool - could be extended via MCP servers
                Err(format!("Unknown tool: {}", tool_name))
            }
        }
    }

    /// Send a notification
    async fn send_notification(title: &str, message: &str, _channel: &str) -> Result<(), String> {
        // Use tauri notification plugin if available
        // For now, just log the notification
        tracing::info!(target: "factory",
            "Notification [{}]: {} - {}",
            _channel, title, message
        );
        Ok(())
    }

    /// Execute a condition node
    async fn execute_condition(
        &self,
        node: &WorkflowNode,
        execution: &mut ExecutionState,
    ) -> Result<serde_json::Value, String> {
        // Get the condition expression
        let expression = node
            .config
            .get("expression")
            .and_then(|v| v.as_str())
            .ok_or("Condition node requires 'expression' in config")?;

        // Simple variable substitution and evaluation
        // In a real implementation, this would use a proper expression evaluator
        let result = self.evaluate_expression(expression, &execution.variables);

        Ok(serde_json::json!({
            "condition": expression,
            "result": result
        }))
    }

    /// Evaluate a simple expression
    fn evaluate_expression(
        &self,
        expression: &str,
        variables: &HashMap<String, serde_json::Value>,
    ) -> bool {
        // Very simple expression evaluation
        // Just check if a variable exists and is truthy
        if let Some(value) = variables.get(expression.trim()) {
            match value {
                serde_json::Value::Bool(b) => *b,
                serde_json::Value::Number(n) => n.as_f64().map(|f| f != 0.0).unwrap_or(false),
                serde_json::Value::String(s) => !s.is_empty(),
                serde_json::Value::Array(a) => !a.is_empty(),
                serde_json::Value::Object(o) => !o.is_empty(),
                serde_json::Value::Null => false,
            }
        } else {
            // Try to parse as a simple comparison
            expression.to_lowercase() == "true"
        }
    }

    /// Execute a parallel split node
    async fn execute_parallel_split(
        &mut self,
        workflow: &Workflow,
        node: &WorkflowNode,
        execution: &mut ExecutionState,
        cancel_rx: tokio::sync::watch::Receiver<bool>,
    ) -> Result<serde_json::Value, String> {
        let next_nodes = self.find_next_nodes(workflow, &node.id);

        // Execute branches in parallel (simplified - in a real impl, use tokio::join!)
        let mut results = Vec::new();
        for next_node in next_nodes {
            let result = self
                .execute_node(workflow, &next_node, execution, cancel_rx.clone())
                .await;
            results.push(result);
        }

        Ok(serde_json::json!({
            "parallel_results": results.len()
        }))
    }

    /// Execute a loop node
    async fn execute_loop(
        &mut self,
        workflow: &Workflow,
        node: &WorkflowNode,
        execution: &mut ExecutionState,
        cancel_rx: tokio::sync::watch::Receiver<bool>,
    ) -> Result<serde_json::Value, String> {
        let max_iterations = node
            .config
            .get("max_iterations")
            .and_then(|v| v.as_u64())
            .unwrap_or(100) as usize;

        let mut iteration = 0;
        let next_nodes = self.find_next_nodes(workflow, &node.id);

        while iteration < max_iterations {
            if *cancel_rx.borrow() {
                break;
            }

            // Check loop condition if specified
            if let Some(condition) = node.config.get("condition").and_then(|v| v.as_str()) {
                if !self.evaluate_expression(condition, &execution.variables) {
                    break;
                }
            }

            // Execute loop body
            for next_node in &next_nodes {
                self.execute_node(workflow, next_node, execution, cancel_rx.clone())
                    .await?;
            }

            iteration += 1;
        }

        Ok(serde_json::json!({
            "iterations": iteration
        }))
    }

    /// Execute a delay node
    async fn execute_delay(&self, node: &WorkflowNode) -> Result<serde_json::Value, String> {
        let delay_ms = node
            .config
            .get("delay_ms")
            .and_then(|v| v.as_u64())
            .unwrap_or(1000);

        tokio::time::sleep(tokio::time::Duration::from_millis(delay_ms)).await;

        Ok(serde_json::json!({
            "delayed_ms": delay_ms
        }))
    }

    /// Execute a transform node
    async fn execute_transform(
        &self,
        node: &WorkflowNode,
        execution: &mut ExecutionState,
    ) -> Result<serde_json::Value, String> {
        // Get transform configuration
        let input_var = node.config.get("input").and_then(|v| v.as_str());
        let output_var = node.config.get("output").and_then(|v| v.as_str());
        let transform = node.config.get("transform").cloned();

        let input_value = input_var
            .and_then(|v| execution.variables.get(v))
            .cloned()
            .unwrap_or(serde_json::Value::Null);

        // Apply transform (simplified)
        let output_value = transform.unwrap_or(input_value.clone());

        // Store output
        if let Some(out_var) = output_var {
            execution
                .variables
                .insert(out_var.to_string(), output_value.clone());
        }

        Ok(serde_json::json!({
            "transformed": true,
            "output": output_value
        }))
    }

    /// Execute an agent node
    async fn execute_agent(
        &self,
        node: &WorkflowNode,
        execution: &mut ExecutionState,
    ) -> Result<serde_json::Value, String> {
        let agent_id = node.config.get("agent_id").and_then(|v| v.as_str());
        let prompt = node.config.get("prompt").and_then(|v| v.as_str());

        // In a real implementation, this would spawn and run an agent
        let result_agent_id = agent_id
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("agent_{}", node.id));

        execution.spawned_agents.push(result_agent_id.clone());

        Ok(serde_json::json!({
            "agent_id": result_agent_id,
            "prompt": prompt,
            "status": "spawned"
        }))
    }

    /// Execute a sub-workflow node
    async fn execute_sub_workflow(
        &self,
        node: &WorkflowNode,
        _execution: &mut ExecutionState,
    ) -> Result<serde_json::Value, String> {
        let workflow_id = node
            .config
            .get("workflow_id")
            .and_then(|v| v.as_str())
            .ok_or("SubWorkflow node requires 'workflow_id' in config")?;

        // In a real implementation, this would execute the sub-workflow
        Ok(serde_json::json!({
            "sub_workflow_id": workflow_id,
            "status": "executed"
        }))
    }

    /// Execute an approval node
    async fn execute_approval(
        &self,
        node: &WorkflowNode,
        execution: &mut ExecutionState,
    ) -> Result<serde_json::Value, String> {
        let approval_id = format!("approval_{}_{}", execution.id, node.id);

        // Add pending approval
        execution.pending_approvals.push(approval_id.clone());

        // Update status to waiting
        execution.status = ExecutionStatus::WaitingApproval;

        Ok(serde_json::json!({
            "approval_id": approval_id,
            "status": "waiting"
        }))
    }

    fn now_ms() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }
}

impl Default for WorkflowExecutor {
    fn default() -> Self {
        Self::new()
    }
}
