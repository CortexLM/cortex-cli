//! Tool registry.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use super::handlers::LocalShellHandler;
use super::spec::{ToolDefinition, ToolHandler, ToolResult};
use crate::agent::tools::{
    LspDiagnosticsTool, LspHoverTool, MultiEditTool, PatchTool, WebFetchTool, WebSearchTool,
};
use crate::error::Result;
use serde_json::{Value, json};

/// A custom plugin tool definition.
#[derive(Debug, Clone)]
pub struct PluginTool {
    pub name: String,
    pub description: String,
    pub parameters: Value,
    pub script_path: PathBuf,
}

/// Registry of available tools.
#[derive(Default)]
pub struct ToolRegistry {
    tools: HashMap<String, ToolDefinition>,
    plugins: HashMap<String, PluginTool>,
    handlers: HashMap<String, Arc<dyn ToolHandler>>,
    /// LSP integration.
    lsp: Option<Arc<crate::integrations::LspIntegration>>,
}

impl std::fmt::Debug for ToolRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ToolRegistry")
            .field("tools", &self.tools)
            .field("plugins", &self.plugins)
            .field("handlers_count", &self.handlers.len())
            .finish()
    }
}

impl ToolRegistry {
    /// Create a new registry with default tools.
    pub fn new() -> Self {
        let mut registry = Self::default();
        registry.register_default_tools();
        registry
    }

    /// Create a new registry and load plugins from standard directories.
    pub async fn new_with_plugins() -> Self {
        let mut registry = Self::new();

        // Load plugins from ~/.cortex/plugins
        if let Some(home) = dirs::home_dir() {
            let plugins_dir = home.join(".cortex").join("plugins");
            if let Ok(count) = registry.load_plugins_from_dir(&plugins_dir).await
                && count > 0
            {
                tracing::info!("Loaded {} plugins from {}", count, plugins_dir.display());
            }
        }

        // Load plugins from .cortex/plugins in current directory
        let local_plugins = std::path::Path::new(".cortex/plugins");
        if let Ok(count) = registry.load_plugins_from_dir(local_plugins).await
            && count > 0
        {
            tracing::info!("Loaded {} local plugins", count);
        }

        registry
    }

    /// Register a tool.
    pub fn register(&mut self, tool: ToolDefinition) {
        self.tools.insert(tool.name.clone(), tool);
    }

    /// Register a tool with handler.
    pub fn register_with_handler(&mut self, tool: ToolDefinition, handler: Arc<dyn ToolHandler>) {
        self.tools.insert(tool.name.clone(), tool);
        self.handlers.insert(handler.name().to_string(), handler);
    }

    /// Set the LSP integration.
    pub fn set_lsp(&mut self, lsp: Arc<crate::integrations::LspIntegration>) {
        self.lsp = Some(lsp);
    }

    /// Get a tool definition.
    pub fn get(&self, name: &str) -> Option<&ToolDefinition> {
        self.tools.get(name)
    }

    /// Get all tool definitions.
    pub fn all(&self) -> Vec<&ToolDefinition> {
        self.tools.values().collect()
    }

    /// Get tool definitions for API.
    pub fn get_definitions(&self) -> Vec<ToolDefinition> {
        self.tools.values().cloned().collect()
    }

    /// Check if a tool is registered.
    pub fn has(&self, name: &str) -> bool {
        self.tools.contains_key(name)
            || self.plugins.contains_key(name)
            || self.handlers.contains_key(name)
    }

    /// Register a plugin tool.
    pub fn register_plugin(&mut self, plugin: PluginTool) {
        // Also register as a regular tool definition
        self.tools.insert(
            plugin.name.clone(),
            ToolDefinition::new(&plugin.name, &plugin.description, plugin.parameters.clone()),
        );
        self.plugins.insert(plugin.name.clone(), plugin);
    }

    /// Load plugins from a directory.
    pub async fn load_plugins_from_dir(&mut self, dir: &std::path::Path) -> Result<usize> {
        let mut count = 0;

        if !dir.exists() {
            return Ok(0);
        }

        let mut entries = match tokio::fs::read_dir(dir).await {
            Ok(e) => e,
            Err(_) => return Ok(0),
        };

        while let Ok(Some(entry)) = entries.next_entry().await {
            let path = entry.path();

            // Look for plugin.json or tool.json files
            if path.is_dir() {
                let plugin_json = path.join("plugin.json");
                let tool_json = path.join("tool.json");

                let config_path = if plugin_json.exists() {
                    Some(plugin_json)
                } else if tool_json.exists() {
                    Some(tool_json)
                } else {
                    None
                };

                if let Some(config_path) = config_path
                    && let Ok(content) = tokio::fs::read_to_string(&config_path).await
                    && let Ok(config) = serde_json::from_str::<Value>(&content)
                {
                    let name = config
                        .get("name")
                        .and_then(|n| n.as_str())
                        .unwrap_or("unknown");
                    let description = config
                        .get("description")
                        .and_then(|d| d.as_str())
                        .unwrap_or("");
                    let parameters = config
                        .get("parameters")
                        .cloned()
                        .unwrap_or(json!({"type": "object", "properties": {}}));
                    let script = config
                        .get("script")
                        .and_then(|s| s.as_str())
                        .unwrap_or("run.sh");

                    let plugin = PluginTool {
                        name: name.to_string(),
                        description: description.to_string(),
                        parameters,
                        script_path: path.join(script),
                    };

                    self.register_plugin(plugin);
                    count += 1;
                }
            }
        }

        Ok(count)
    }

    /// Get list of registered plugins.
    pub fn list_plugins(&self) -> Vec<&PluginTool> {
        self.plugins.values().collect()
    }

    /// Execute a tool.
    pub async fn execute(&self, name: &str, arguments: Value) -> Result<ToolResult> {
        let mut context =
            super::context::ToolContext::new(std::env::current_dir().unwrap_or_default());
        if let Some(lsp) = &self.lsp {
            context = context.with_lsp(lsp.clone());
        }
        self.execute_with_context(name, arguments, context).await
    }

    /// Execute a tool with a custom context (for output streaming support).
    pub async fn execute_with_context(
        &self,
        name: &str,
        arguments: Value,
        context: super::context::ToolContext,
    ) -> Result<ToolResult> {
        if !self.has(name) {
            return Ok(ToolResult::error(format!("Unknown tool: {name}")));
        }

        // Check if it's a dynamic handler first
        if let Some(handler) = self.handlers.get(name) {
            return handler.execute(arguments, &context).await;
        }

        // Check if it's a plugin tool next
        if let Some(plugin) = self.plugins.get(name) {
            return self.execute_plugin(plugin, arguments).await;
        }

        // Dispatch to handler based on tool name
        // Note: "Execute" is handled by LocalShellHandler via the handlers map above
        match name {
            "Read" => self.execute_read_file(arguments).await,
            "Create" => self.execute_write_file(arguments).await,
            "LS" => self.execute_list_dir(arguments).await,
            "SearchFiles" => self.execute_search_files(arguments).await,
            "Edit" => self.execute_edit_file(arguments).await,
            "Grep" => self.execute_grep(arguments).await,
            "Glob" => self.execute_glob(arguments).await,
            "FetchUrl" | "WebFetch" => self.execute_fetch_url(arguments).await,
            "TodoWrite" => self.execute_todo_write(arguments).await,
            "TodoRead" => self.execute_todo_read(arguments).await,
            "Task" => self.execute_task(arguments).await,
            "ListSubagents" => self.execute_list_subagents(arguments).await,
            "LspDiagnostics" => self.execute_lsp_diagnostics(arguments).await,
            "LspHover" => self.execute_lsp_hover(arguments).await,
            "LspSymbols" => self.execute_lsp_symbols(arguments).await,
            _ => Ok(ToolResult::error(format!("Tool not implemented: {name}"))),
        }
    }

    /// Execute a plugin tool.
    async fn execute_plugin(&self, plugin: &PluginTool, arguments: Value) -> Result<ToolResult> {
        if !plugin.script_path.exists() {
            return Ok(ToolResult::error(format!(
                "Plugin script not found: {}",
                plugin.script_path.display()
            )));
        }

        // Serialize arguments to JSON for the script
        let args_json = serde_json::to_string(&arguments).unwrap_or_default();

        // Execute the plugin script
        let output = tokio::process::Command::new(&plugin.script_path)
            .arg(&args_json)
            .env("CORTEX_PLUGIN_ARGS", &args_json)
            .output()
            .await;

        match output {
            Ok(output) => {
                let stdout = String::from_utf8_lossy(&output.stdout);
                let stderr = String::from_utf8_lossy(&output.stderr);

                if output.status.success() {
                    Ok(ToolResult::success(stdout.to_string()))
                } else {
                    Ok(ToolResult::error(format!("{stdout}{stderr}")))
                }
            }
            Err(e) => Ok(ToolResult::error(format!("Failed to execute plugin: {e}"))),
        }
    }

    async fn execute_read_file(&self, args: Value) -> Result<ToolResult> {
        // Support both "file_path" (new) and "path" (legacy)
        let path = args
            .get("file_path")
            .or_else(|| args.get("path"))
            .and_then(|p| p.as_str())
            .ok_or_else(|| {
                crate::error::CortexError::InvalidInput("file_path is required".into())
            })?;

        match tokio::fs::read_to_string(path).await {
            Ok(content) => Ok(ToolResult::success(content)),
            Err(e) => Ok(ToolResult::error(format!("Failed to read file: {e}"))),
        }
    }

    async fn execute_write_file(&self, args: Value) -> Result<ToolResult> {
        // Support both "file_path" (new) and "path" (legacy)
        let path = args
            .get("file_path")
            .or_else(|| args.get("path"))
            .and_then(|p| p.as_str())
            .ok_or_else(|| {
                crate::error::CortexError::InvalidInput("file_path is required".into())
            })?;
        let content = args
            .get("content")
            .and_then(|c| c.as_str())
            .ok_or_else(|| crate::error::CortexError::InvalidInput("content is required".into()))?;

        match tokio::fs::write(path, content).await {
            Ok(_) => Ok(ToolResult::success(format!(
                "Wrote {} bytes to {}",
                content.len(),
                path
            ))),
            Err(e) => Ok(ToolResult::error(format!("Failed to write file: {e}"))),
        }
    }

    async fn execute_list_dir(&self, args: Value) -> Result<ToolResult> {
        // Support both "directory_path" (new) and "path" (legacy)
        let path = args
            .get("directory_path")
            .or_else(|| args.get("path"))
            .and_then(|p| p.as_str())
            .unwrap_or(".");

        let mut entries = Vec::new();
        let mut dir = match tokio::fs::read_dir(path).await {
            Ok(d) => d,
            Err(e) => {
                return Ok(ToolResult::error(format!("Failed to read directory: {e}")));
            }
        };

        while let Ok(Some(entry)) = dir.next_entry().await {
            let name = entry.file_name().to_string_lossy().to_string();
            let meta = entry.metadata().await.ok();
            let suffix = if meta
                .as_ref()
                .map(std::fs::Metadata::is_dir)
                .unwrap_or(false)
            {
                "/"
            } else {
                ""
            };
            entries.push(format!("{name}{suffix}"));
        }

        entries.sort();
        Ok(ToolResult::success(entries.join("\n")))
    }

    async fn execute_search_files(&self, args: Value) -> Result<ToolResult> {
        let pattern = args
            .get("pattern")
            .and_then(|p| p.as_str())
            .ok_or_else(|| crate::error::CortexError::InvalidInput("pattern is required".into()))?;
        let path = args.get("path").and_then(|p| p.as_str()).unwrap_or(".");

        let output = tokio::process::Command::new("find")
            .args([path, "-name", pattern])
            .output()
            .await;

        match output {
            Ok(output) => {
                let stdout = String::from_utf8_lossy(&output.stdout);
                Ok(ToolResult::success(stdout.to_string()))
            }
            Err(e) => Ok(ToolResult::error(format!("Search failed: {e}"))),
        }
    }

    async fn execute_edit_file(&self, args: Value) -> Result<ToolResult> {
        let file_path = args
            .get("file_path")
            .and_then(|p| p.as_str())
            .ok_or_else(|| {
                crate::error::CortexError::InvalidInput("file_path is required".into())
            })?;
        let old_str = args
            .get("old_str")
            .and_then(|s| s.as_str())
            .ok_or_else(|| crate::error::CortexError::InvalidInput("old_str is required".into()))?;
        let new_str = args
            .get("new_str")
            .and_then(|s| s.as_str())
            .ok_or_else(|| crate::error::CortexError::InvalidInput("new_str is required".into()))?;
        let change_all = args
            .get("change_all")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);

        let content = match tokio::fs::read_to_string(file_path).await {
            Ok(c) => c,
            Err(e) => return Ok(ToolResult::error(format!("Failed to read file: {e}"))),
        };

        if !content.contains(old_str) {
            return Ok(ToolResult::error(format!(
                "Could not find the specified text in {file_path}"
            )));
        }

        if !change_all {
            let count = content.matches(old_str).count();
            if count > 1 {
                return Ok(ToolResult::error(format!(
                    "Found {count} occurrences. Use change_all=true or provide more context."
                )));
            }
        }

        let new_content = if change_all {
            content.replace(old_str, new_str)
        } else {
            content.replacen(old_str, new_str, 1)
        };

        match tokio::fs::write(file_path, new_content).await {
            Ok(_) => Ok(ToolResult::success(format!(
                "Successfully edited {file_path}"
            ))),
            Err(e) => Ok(ToolResult::error(format!("Failed to write file: {e}"))),
        }
    }

    async fn execute_grep(&self, args: Value) -> Result<ToolResult> {
        let pattern = args
            .get("pattern")
            .and_then(|p| p.as_str())
            .ok_or_else(|| crate::error::CortexError::InvalidInput("pattern is required".into()))?;
        let path = args.get("path").and_then(|p| p.as_str()).unwrap_or(".");
        let case_insensitive = args
            .get("case_insensitive")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);

        let mut cmd_args = vec!["-r", "-l"];
        if case_insensitive {
            cmd_args.push("-i");
        }
        cmd_args.push(pattern);
        cmd_args.push(path);

        let output = tokio::process::Command::new("grep")
            .args(&cmd_args)
            .output()
            .await;

        match output {
            Ok(output) => {
                let stdout = String::from_utf8_lossy(&output.stdout);
                if stdout.is_empty() {
                    Ok(ToolResult::success("No matches found"))
                } else {
                    Ok(ToolResult::success(stdout.to_string()))
                }
            }
            Err(e) => Ok(ToolResult::error(format!("Grep failed: {e}"))),
        }
    }

    async fn execute_glob(&self, args: Value) -> Result<ToolResult> {
        let patterns = args
            .get("patterns")
            .and_then(|p| p.as_array())
            .map(|arr| arr.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>())
            .unwrap_or_default();
        let folder = args.get("folder").and_then(|p| p.as_str()).unwrap_or(".");

        if patterns.is_empty() {
            return Ok(ToolResult::error("At least one pattern is required"));
        }

        let mut results = Vec::new();
        for pattern in &patterns {
            let output = tokio::process::Command::new("find")
                .args([folder, "-name", pattern])
                .output()
                .await;

            if let Ok(output) = output {
                let stdout = String::from_utf8_lossy(&output.stdout);
                for line in stdout.lines() {
                    if !line.is_empty() && !results.contains(&line.to_string()) {
                        results.push(line.to_string());
                    }
                }
            }
        }

        results.sort();
        if results.is_empty() {
            Ok(ToolResult::success("No files found matching the patterns"))
        } else {
            Ok(ToolResult::success(results.join("\n")))
        }
    }

    async fn execute_fetch_url(&self, args: Value) -> Result<ToolResult> {
        let tool = WebFetchTool::new();
        let context = crate::tools::ToolContext::new(std::env::current_dir().unwrap_or_default());
        tool.execute(args, &context).await
    }

    async fn execute_todo_write(&self, args: Value) -> Result<ToolResult> {
        let todos = args
            .get("todos")
            .and_then(|t| t.as_array())
            .cloned()
            .unwrap_or_default();

        let mut output = String::from("TODO List Updated\n\n");
        for todo in &todos {
            let id = todo.get("id").and_then(|v| v.as_str()).unwrap_or("?");
            let content = todo.get("content").and_then(|v| v.as_str()).unwrap_or("");
            let status = todo
                .get("status")
                .and_then(|v| v.as_str())
                .unwrap_or("pending");
            let priority = todo
                .get("priority")
                .and_then(|v| v.as_str())
                .unwrap_or("medium");

            let status_icon = match status {
                "in_progress" => "[~]",
                "completed" => "[x]",
                _ => "[ ]",
            };
            let priority_icon = match priority {
                "high" => "!!!",
                "low" => "!",
                _ => "!!",
            };

            output.push_str(&format!("{status_icon} {priority_icon} {id}: {content}\n"));
        }

        Ok(ToolResult::success(output))
    }

    async fn execute_todo_read(&self, _args: Value) -> Result<ToolResult> {
        Ok(ToolResult::success("No todos stored (stateless execution)"))
    }

    async fn execute_task(&self, args: Value) -> Result<ToolResult> {
        // Use the SimpleTaskHandler for registry-based execution
        // Full subagent execution happens through the orchestrator
        let handler = super::handlers::SimpleTaskHandler::new();
        let context = super::context::ToolContext::new(std::env::current_dir().unwrap_or_default());
        handler.execute(args, &context).await
    }

    async fn execute_list_subagents(&self, args: Value) -> Result<ToolResult> {
        let handler = super::handlers::ListSubagentsHandler::new();
        let context = super::context::ToolContext::new(std::env::current_dir().unwrap_or_default());
        handler.execute(args, &context).await
    }

    async fn execute_lsp_diagnostics(&self, args: Value) -> Result<ToolResult> {
        let path = args.get("path").and_then(|p| p.as_str());
        let severity_filter = args.get("severity").and_then(|s| s.as_str());

        // Use compiler/linter to get diagnostics
        let mut output = String::new();
        let mut error_count = 0;
        let mut warning_count = 0;

        // Detect language from file extension and run appropriate checker
        if let Some(file_path) = path {
            let ext = std::path::Path::new(file_path)
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("");

            let check_output = match ext {
                "rs" => {
                    tokio::process::Command::new("cargo")
                        .args(["check", "--message-format=short"])
                        .output()
                        .await
                }
                "py" => {
                    tokio::process::Command::new("python3")
                        .args(["-m", "py_compile", file_path])
                        .output()
                        .await
                }
                "js" | "ts" | "jsx" | "tsx" => {
                    tokio::process::Command::new("npx")
                        .args(["tsc", "--noEmit", file_path])
                        .output()
                        .await
                }
                "go" => {
                    tokio::process::Command::new("go")
                        .args(["vet", file_path])
                        .output()
                        .await
                }
                _ => {
                    return Ok(ToolResult::success(format!(
                        "No LSP diagnostics available for .{ext} files"
                    )));
                }
            };

            match check_output {
                Ok(result) => {
                    let stdout = String::from_utf8_lossy(&result.stdout);
                    let stderr = String::from_utf8_lossy(&result.stderr);

                    // Parse output for errors/warnings
                    for line in stdout.lines().chain(stderr.lines()) {
                        let line_lower = line.to_lowercase();
                        if line_lower.contains("error") {
                            error_count += 1;
                            if severity_filter.is_none() || severity_filter == Some("error") {
                                output.push_str(&format!("[ERROR] {line}\n"));
                            }
                        } else if line_lower.contains("warning") {
                            warning_count += 1;
                            if severity_filter.is_none() || severity_filter == Some("warning") {
                                output.push_str(&format!("[WARN] {line}\n"));
                            }
                        }
                    }

                    if error_count == 0 && warning_count == 0 {
                        output = format!("[OK] No diagnostics found for {file_path}");
                    } else {
                        output = format!(
                            "Diagnostics for {file_path}: {error_count} error(s), {warning_count} warning(s)\n\n{output}"
                        );
                    }
                }
                Err(e) => {
                    output = format!("Failed to run diagnostics: {e}");
                }
            }
        } else {
            // Run workspace-wide diagnostics
            let cargo_check = tokio::process::Command::new("cargo")
                .args(["check", "--message-format=short"])
                .output()
                .await;

            match cargo_check {
                Ok(result) => {
                    let stderr = String::from_utf8_lossy(&result.stderr);
                    for line in stderr.lines() {
                        if line.contains("error") {
                            error_count += 1;
                            output.push_str(&format!("[ERROR] {line}\n"));
                        } else if line.contains("warning") {
                            warning_count += 1;
                            output.push_str(&format!("[WARN] {line}\n"));
                        }
                    }

                    if output.is_empty() {
                        output = "[OK] No diagnostics found in workspace".to_string();
                    } else {
                        output = format!(
                            "Workspace diagnostics: {error_count} error(s), {warning_count} warning(s)\n\n{output}"
                        );
                    }
                }
                Err(_) => {
                    output = "No Rust project found. Try specifying a file path.".to_string();
                }
            }
        }

        Ok(ToolResult::success(output))
    }

    async fn execute_lsp_hover(&self, args: Value) -> Result<ToolResult> {
        let file = args
            .get("file")
            .and_then(|f| f.as_str())
            .ok_or_else(|| crate::error::CortexError::InvalidInput("file is required".into()))?;
        let line = args
            .get("line")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(1) as usize;
        let column = args
            .get("column")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(1) as usize;

        // Read the file and extract context around the position
        let content = match tokio::fs::read_to_string(file).await {
            Ok(c) => c,
            Err(e) => return Ok(ToolResult::error(format!("Failed to read file: {e}"))),
        };

        let lines: Vec<&str> = content.lines().collect();
        if line == 0 || line > lines.len() {
            return Ok(ToolResult::error(format!(
                "Line {} is out of range (file has {} lines)",
                line,
                lines.len()
            )));
        }

        let target_line = lines[line - 1];

        // Extract the word at the given column
        let chars: Vec<char> = target_line.chars().collect();
        let col = column.saturating_sub(1).min(chars.len().saturating_sub(1));

        // Find word boundaries
        let mut start = col;
        let mut end = col;

        while start > 0 && (chars[start - 1].is_alphanumeric() || chars[start - 1] == '_') {
            start -= 1;
        }
        while end < chars.len() && (chars[end].is_alphanumeric() || chars[end] == '_') {
            end += 1;
        }

        let word: String = chars[start..end].iter().collect();

        if word.is_empty() {
            return Ok(ToolResult::success(
                "No symbol found at cursor position".to_string(),
            ));
        }

        // Try to find definition/documentation
        let ext = std::path::Path::new(file)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("");

        let mut hover_info = format!("Symbol: `{word}`\n");
        hover_info.push_str(&format!("Location: {file}:{line}:{column}\n"));
        hover_info.push_str(&format!("Context: {}\n", target_line.trim()));

        // Add language-specific hints
        match ext {
            "rs" => {
                hover_info.push_str("\n[Rust] Use `cargo doc --open` for full documentation");
            }
            "py" => {
                hover_info.push_str("\n[Python] Use `help()` in REPL for documentation");
            }
            "js" | "ts" => {
                hover_info.push_str("\n[JS/TS] Check type definitions in node_modules/@types");
            }
            _ => {}
        }

        Ok(ToolResult::success(hover_info))
    }

    async fn execute_lsp_symbols(&self, args: Value) -> Result<ToolResult> {
        let query = args.get("query").and_then(|q| q.as_str()).unwrap_or("");
        let path = args.get("path").and_then(|p| p.as_str()).unwrap_or(".");

        // Use ctags or similar to find symbols
        let output = tokio::process::Command::new("grep")
            .args([
                "-r",
                "-n",
                "-E",
                &format!(
                    "(fn |def |class |struct |enum |interface |type |const |let |var ).*{query}.*"
                ),
                "--include=*.rs",
                "--include=*.py",
                "--include=*.js",
                "--include=*.ts",
                "--include=*.go",
                "--include=*.java",
                "--include=*.c",
                "--include=*.cpp",
                path,
            ])
            .output()
            .await;

        match output {
            Ok(output) => {
                let stdout = String::from_utf8_lossy(&output.stdout);
                let lines: Vec<&str> = stdout.lines().take(50).collect();

                if lines.is_empty() {
                    return Ok(ToolResult::success(format!(
                        "No symbols found matching '{query}'"
                    )));
                }

                let mut result =
                    format!("Found {} symbol(s) matching '{}':\n\n", lines.len(), query);
                for line in lines {
                    result.push_str(&format!("> {line}\n"));
                }

                Ok(ToolResult::success(result))
            }
            Err(e) => Ok(ToolResult::error(format!("Symbol search failed: {e}"))),
        }
    }

    fn register_default_tools(&mut self) {
        // Execute (was local_shell) - use handler for proper process isolation
        self.register_with_handler(
            ToolDefinition::new(
                "Execute",
                "Execute a shell command on the local system. Use for running CLI tools, scripts, and system commands. \
                Long-running processes may timeout.",
                json!({
                    "type": "object",
                    "properties": {
                        "command": {
                            "type": "array",
                            "items": { "type": "string" },
                            "description": "Command and arguments to execute"
                        },
                        "workdir": {
                            "type": "string",
                            "description": "Working directory (optional, defaults to cwd)"
                        },
                        "timeout": {
                            "type": "integer",
                            "description": "Timeout in milliseconds (optional)"
                        }
                    },
                    "required": ["command"]
                }),
            ),
            Arc::new(LocalShellHandler::new()),
        );

        // ApplyPatch (was apply_patch)
        self.register_with_handler(
            ToolDefinition::new(
                "ApplyPatch",
                "Apply changes to files using a unified diff format. Supports creating, modifying, and deleting files.",
                json!({
                    "type": "object",
                    "properties": {
                        "patch": {
                            "type": "string",
                            "description": "Unified diff patch to apply"
                        },
                        "dry_run": {
                            "type": "boolean",
                            "description": "If true, only check if patch can be applied without making changes",
                            "default": false
                        }
                    },
                    "required": ["patch"]
                }),
            ),
            Arc::new(PatchTool::new()),
        );

        // Read - Read file contents
        self.register(ToolDefinition::new(
            "Read",
            "Read the contents of a file. By default reads entire file, but for large files results are truncated. Use offset and limit for specific portions. Requires absolute file paths.",
            json!({
                "type": "object",
                "properties": {
                    "file_path": {
                        "type": "string",
                        "description": "The absolute path to the file to read (must be absolute, not relative)"
                    },
                    "offset": {
                        "type": "integer",
                        "description": "The line number to start reading from (0-based, defaults to 0)"
                    },
                    "limit": {
                        "type": "integer",
                        "description": "The maximum number of lines to read (defaults to 2400)"
                    }
                },
                "required": ["file_path"]
            }),
        ));

        // LS - List directory contents
        self.register(ToolDefinition::new(
            "LS",
            "List the contents of a directory with optional pattern-based filtering. Prefer usage of Grep and Glob tools for more targeted searches. Requires absolute directory paths.",
            json!({
                "type": "object",
                "properties": {
                    "directory_path": {
                        "type": "string",
                        "description": "The absolute path to the directory to list (must be absolute, not relative)"
                    },
                    "ignorePatterns": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Array of glob patterns to ignore when listing files and directories. Example: [\"node_modules/**\", \"*.log\"]"
                    }
                },
                "required": []
            }),
        ));

        // Create - Create a new file
        self.register(ToolDefinition::new(
            "Create",
            "Creates a new file on the file system with the specified content. Prefer editing existing files unless you need to create a new file.",
            json!({
                "type": "object",
                "properties": {
                    "file_path": {
                        "type": "string",
                        "description": "The path to the file for the new file"
                    },
                    "content": {
                        "type": "string",
                        "description": "The content to write to the file"
                    }
                },
                "required": ["file_path", "content"]
            }),
        ));

        // SearchFiles (was search_files)
        self.register(ToolDefinition::new(
            "SearchFiles",
            "Search for files matching a pattern.",
            json!({
                "type": "object",
                "properties": {
                    "pattern": {
                        "type": "string",
                        "description": "Search pattern (glob or regex)"
                    },
                    "path": {
                        "type": "string",
                        "description": "Directory to search in"
                    },
                    "content_pattern": {
                        "type": "string",
                        "description": "Pattern to search within file contents"
                    }
                },
                "required": ["pattern"]
            }),
        ));

        // WebSearch (was web_search)
        self.register_with_handler(
            ToolDefinition::new(
                "WebSearch",
                "Search the web for information using Exa AI. Returns relevant results from the internet.",
                json!({
                    "type": "object",
                    "properties": {
                        "query": {
                            "type": "string",
                            "description": "Search query"
                        },
                        "num_results": {
                            "type": "integer",
                            "description": "Number of results to return (default: 8)"
                        },
                        "category": {
                            "type": "string",
                            "description": "Category of search: 'company', 'research paper', 'news', etc."
                        },
                        "include_domains": {
                            "type": "array",
                            "items": { "type": "string" },
                            "description": "Limit results to these domains"
                        },
                        "exclude_domains": {
                            "type": "array",
                            "items": { "type": "string" },
                            "description": "Exclude results from these domains"
                        },
                        "use_neural": {
                            "type": "boolean",
                            "description": "Use neural search for better relevance"
                        },
                        "livecrawl": {
                            "type": "string",
                            "enum": ["fallback", "preferred"],
                            "description": "Live crawl mode"
                        },
                        "type": {
                            "type": "string",
                            "enum": ["auto", "fast", "deep"],
                            "description": "Search type"
                        },
                        "context_max_characters": {
                            "type": "integer",
                            "description": "Max characters for context"
                        }
                    },
                    "required": ["query"]
                }),
            ),
            Arc::new(WebSearchTool::new()),
        );

        // Edit (was edit_file)
        self.register(ToolDefinition::new(
            "Edit",
            "Edit the contents of a file by finding and replacing text. The old_str must be unique in the file, or change_all must be true.",
            json!({
                "type": "object",
                "properties": {
                    "file_path": {
                        "type": "string",
                        "description": "The path to the file to edit"
                    },
                    "old_str": {
                        "type": "string",
                        "description": "The exact text to find and replace in the file"
                    },
                    "new_str": {
                        "type": "string",
                        "description": "The text to replace the old_str with"
                    },
                    "change_all": {
                        "type": "boolean",
                        "description": "Whether to replace all occurrences (true) or just the first one (false). Defaults to false."
                    }
                },
                "required": ["file_path", "old_str", "new_str"]
            }),
        ));

        // Grep
        self.register(ToolDefinition::new(
            "Grep",
            "High-performance file content search. Searches for patterns in file contents with regex support.",
            json!({
                "type": "object",
                "properties": {
                    "pattern": {
                        "type": "string",
                        "description": "A search pattern to match in file contents. Supports regex syntax."
                    },
                    "path": {
                        "type": "string",
                        "description": "Path to a file or directory to search in. Defaults to current directory."
                    },
                    "case_insensitive": {
                        "type": "boolean",
                        "description": "Perform case-insensitive matching."
                    },
                    "line_numbers": {
                        "type": "boolean",
                        "description": "Show line numbers in output."
                    },
                    "context": {
                        "type": "integer",
                        "description": "Number of lines to show before and after each match."
                    },
                    "context_before": {
                        "type": "integer",
                        "description": "Number of lines to show before each match."
                    },
                    "context_after": {
                        "type": "integer",
                        "description": "Number of lines to show after each match."
                    },
                    "glob_pattern": {
                        "type": "string",
                        "description": "Glob pattern to filter files. Example: \"*.js\" for JavaScript files."
                    },
                    "output_mode": {
                        "type": "string",
                        "enum": ["file_paths", "content"],
                        "description": "Output format: 'file_paths' returns only matching file paths, 'content' returns matching lines with context."
                    },
                    "head_limit": {
                        "type": "integer",
                        "description": "Limit output to first N lines/entries."
                    }
                },
                "required": ["pattern"]
            }),
        ));

        // Glob
        self.register(ToolDefinition::new(
            "Glob",
            "Advanced file path search using glob patterns with multiple pattern support and exclusions.",
            json!({
                "type": "object",
                "properties": {
                    "patterns": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Array of glob patterns to match file paths. Examples: [\"*.js\", \"*.ts\"] for JavaScript and TypeScript files."
                    },
                    "folder": {
                        "type": "string",
                        "description": "Path to the directory to search in. Defaults to current directory."
                    },
                    "exclude_patterns": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Array of glob patterns to exclude from results."
                    }
                },
                "required": ["patterns"]
            }),
        ));

        // FetchUrl
        self.register(ToolDefinition::new(
            "FetchUrl",
            "Scrapes content from URLs and returns the contents. Use for fetching web pages, API responses, and documents.",
            json!({
                "type": "object",
                "properties": {
                    "url": {
                        "type": "string",
                        "description": "The URL to fetch content from. Must be a valid http:// or https:// URL."
                    },
                    "format": {
                        "type": "string",
                        "enum": ["text", "markdown", "html"],
                        "description": "The format to return the content in (default: markdown)"
                    },
                    "timeout": {
                        "type": "integer",
                        "description": "Optional timeout in seconds"
                    }
                },
                "required": ["url"]
            }),
        ));

        // WebFetch
        self.register(ToolDefinition::new(
            "WebFetch",
            "Scrapes content from URLs and returns the contents. Improved version with better markdown conversion and metadata extraction.",
            json!({
                "type": "object",
                "properties": {
                    "url": {
                        "type": "string",
                        "description": "The URL to fetch content from. Must be a valid http:// or https:// URL."
                    },
                    "format": {
                        "type": "string",
                        "enum": ["text", "markdown", "html"],
                        "description": "The format to return the content in (default: markdown)"
                    },
                    "timeout": {
                        "type": "integer",
                        "description": "Optional timeout in seconds"
                    }
                },
                "required": ["url"]
            }),
        ));

        // TodoWrite
        self.register(ToolDefinition::new(
            "TodoWrite",
            "Draft and maintain a structured todo list for the current coding session. Helps organize multi-step work and track progress.",
            json!({
                "type": "object",
                "properties": {
                    "todos": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "id": {
                                    "type": "string",
                                    "description": "A unique identifier for the todo item"
                                },
                                "content": {
                                    "type": "string",
                                    "description": "The content of the todo item"
                                },
                                "status": {
                                    "type": "string",
                                    "enum": ["pending", "in_progress", "completed"],
                                    "description": "The status of the todo item"
                                },
                                "priority": {
                                    "type": "string",
                                    "enum": ["high", "medium", "low"],
                                    "description": "The priority level of the todo item"
                                }
                            },
                            "required": ["id", "content", "status", "priority"]
                        },
                        "description": "The todo list items"
                    }
                },
                "required": ["todos"]
            }),
        ));

        // TodoRead
        self.register(ToolDefinition::new(
            "TodoRead",
            "Read the current todo list to see progress and remaining tasks.",
            json!({
                "type": "object",
                "properties": {},
                "required": []
            }),
        ));

        // MultiEdit - Edit multiple files in one operation
        self.register_with_handler(
            ToolDefinition::new(
                "MultiEdit",
                "Edit multiple files in a single operation. More efficient than multiple Edit calls when making related changes across files. \
                This tool ensures atomic application - either all edits succeed or none are applied.",
                json!({
                    "type": "object",
                    "properties": {
                        "edits": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "file_path": {
                                        "type": "string",
                                        "description": "The path to the file to edit"
                                    },
                                    "old_str": {
                                        "type": "string",
                                        "description": "The exact text to find and replace"
                                    },
                                    "new_str": {
                                        "type": "string",
                                        "description": "The text to replace with"
                                    },
                                    "change_all": {
                                        "type": "boolean",
                                        "description": "Whether to replace all occurrences (true) or just the first one (false). Defaults to false."
                                    }
                                },
                                "required": ["file_path", "old_str", "new_str"]
                            },
                            "description": "Array of edit operations to perform"
                        }
                    },
                    "required": ["edits"]
                }),
            ),
            Arc::new(MultiEditTool::new()),
        );

        // Task - Spawn a subagent for complex tasks
        // Uses the definition from TaskHandler for consistency
        self.register(super::handlers::task::SimpleTaskHandler::definition());

        // ListSubagents - List available subagent types
        self.register(super::handlers::task::ListSubagentsHandler::definition());

        // LspDiagnostics - Get compiler/linter diagnostics
        self.register_with_handler(
            ToolDefinition::new(
                "LspDiagnostics",
                "Get compiler and linter diagnostics for a file or workspace. Supports Rust, Python, JavaScript/TypeScript, and Go.",
                json!({
                    "type": "object",
                    "properties": {
                        "path": {
                            "type": "string",
                            "description": "File path to check. If omitted, checks entire workspace."
                        },
                        "severity": {
                            "type": "string",
                            "enum": ["error", "warning", "all"],
                            "description": "Filter by severity level (default: all)"
                        }
                    },
                    "required": []
                }),
            ),
            Arc::new(LspDiagnosticsTool::new_handler()),
        );

        // LspHover - Get hover information for a symbol
        self.register_with_handler(
            ToolDefinition::new(
                "LspHover",
                "Get type information and documentation for a symbol at a specific position. Useful for understanding code.",
                json!({
                    "type": "object",
                    "properties": {
                        "file": {
                            "type": "string",
                            "description": "File path containing the symbol"
                        },
                        "line": {
                            "type": "integer",
                            "description": "Line number (1-based)"
                        },
                        "column": {
                            "type": "integer",
                            "description": "Column number (1-based)"
                        }
                    },
                    "required": ["file", "line", "column"]
                }),
            ),
            Arc::new(LspHoverTool::new()),
        );

        // LspSymbols - Search for symbols in the workspace
        self.register(ToolDefinition::new(
            "LspSymbols",
            "Search for symbols (functions, classes, types, etc.) in the workspace. Use for navigating large codebases.",
            json!({
                "type": "object",
                "properties": {
                    "query": {
                        "type": "string",
                        "description": "Symbol name or partial name to search for"
                    },
                    "path": {
                        "type": "string",
                        "description": "Directory to search in (default: current directory)"
                    }
                },
                "required": ["query"]
            }),
        ));

        // Plan - Present comprehensive implementation plan with multi-agent analysis
        self.register(ToolDefinition::new(
            "Plan",
            "Present a comprehensive implementation plan with multi-agent expert analysis for user approval. Include security, architecture, performance, and other expert perspectives.",
            json!({
                "type": "object",
                "properties": {
                    "title": {
                        "type": "string",
                        "description": "Short title for the plan"
                    },
                    "description": {
                        "type": "string",
                        "description": "Detailed description of what will be implemented and the overall approach"
                    },
                    "architecture": {
                        "type": "string",
                        "description": "High-level architecture description"
                    },
                    "tech_stack": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Technologies, frameworks, and tools to be used"
                    },
                    "tasks": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "id": { "type": "string" },
                                "title": { "type": "string" },
                                "description": { "type": "string" },
                                "subtasks": {
                                    "type": "array",
                                    "items": { "type": "string" }
                                },
                                "dependencies": {
                                    "type": "array",
                                    "items": { "type": "string" },
                                    "description": "IDs of tasks this depends on"
                                },
                                "complexity": {
                                    "type": "string",
                                    "enum": ["low", "medium", "high", "critical"]
                                },
                                "estimated_time": { "type": "string" },
                                "status": {
                                    "type": "string",
                                    "enum": ["pending", "in_progress", "completed"]
                                }
                            },
                            "required": ["id", "title"]
                        },
                        "description": "List of tasks with subtasks and dependencies"
                    },
                    "use_cases": {
                        "type": "array",
                        "items": {
                            "oneOf": [
                                { "type": "string" },
                                {
                                    "type": "object",
                                    "properties": {
                                        "name": { "type": "string" },
                                        "description": { "type": "string" },
                                        "actors": { "type": "array", "items": { "type": "string" } },
                                        "flow": { "type": "array", "items": { "type": "string" } }
                                    }
                                }
                            ]
                        },
                        "description": "User stories and use cases"
                    },
                    "agent_analyses": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "agent": {
                                    "type": "string",
                                    "description": "Name of the expert agent (e.g., 'Security Analyst', 'Performance Engineer')"
                                },
                                "role": {
                                    "type": "string",
                                    "description": "Role description"
                                },
                                "findings": {
                                    "type": "array",
                                    "items": { "type": "string" },
                                    "description": "Key findings from analysis"
                                },
                                "recommendations": {
                                    "type": "array",
                                    "items": { "type": "string" },
                                    "description": "Recommendations and best practices"
                                },
                                "risk_level": {
                                    "type": "string",
                                    "enum": ["low", "medium", "high", "critical"]
                                },
                                "priority_items": {
                                    "type": "array",
                                    "items": { "type": "string" }
                                }
                            },
                            "required": ["agent", "role", "findings", "recommendations"]
                        },
                        "description": "Expert analyses from different perspectives (security, performance, UX, etc.)"
                    },
                    "risks": {
                        "type": "array",
                        "items": {
                            "oneOf": [
                                { "type": "string" },
                                {
                                    "type": "object",
                                    "properties": {
                                        "risk": { "type": "string" },
                                        "level": { "type": "string", "enum": ["low", "medium", "high", "critical"] },
                                        "mitigation": { "type": "string" }
                                    }
                                }
                            ]
                        },
                        "description": "Identified risks and mitigation strategies"
                    },
                    "success_criteria": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Criteria to determine if implementation is successful"
                    },
                    "timeline": {
                        "type": "string",
                        "description": "Estimated timeline for completion"
                    },
                    "estimated_changes": {
                        "type": "string",
                        "description": "Brief estimate of scope (e.g., 'Small: ~50 lines', 'Large: ~1000 lines')"
                    }
                },
                "required": ["title", "description", "tasks", "agent_analyses"]
            }),
        ));

        // Questions - Interactive form for gathering requirements
        self.register(ToolDefinition::new(
            "Questions",
            "Ask the user a series of questions to gather requirements. Each question can have predefined options or allow free text input. Use this tool when you need to collect structured information from the user.",
            json!({
                "type": "object",
                "properties": {
                    "title": {
                        "type": "string",
                        "description": "Title for the questions form"
                    },
                    "description": {
                        "type": "string",
                        "description": "Brief description of why these questions are being asked"
                    },
                    "questions": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "id": {
                                    "type": "string",
                                    "description": "Unique identifier for the question"
                                },
                                "question": {
                                    "type": "string",
                                    "description": "The question text"
                                },
                                "type": {
                                    "type": "string",
                                    "enum": ["single", "multiple", "text", "number"],
                                    "description": "Question type: single (radio), multiple (checkbox), text (free input), number (numeric)"
                                },
                                "options": {
                                    "type": "array",
                                    "items": {
                                        "type": "object",
                                        "properties": {
                                            "value": { "type": "string" },
                                            "label": { "type": "string" },
                                            "description": { "type": "string" },
                                            "selected": { 
                                                "type": "boolean",
                                                "description": "Whether this option should be pre-selected as recommended"
                                            }
                                        },
                                        "required": ["value", "label"]
                                    },
                                    "description": "Predefined options for single/multiple choice questions"
                                },
                                "placeholder": {
                                    "type": "string",
                                    "description": "Placeholder text for text/number inputs"
                                },
                                "required": {
                                    "type": "boolean",
                                    "description": "Whether an answer is required"
                                },
                                "allow_custom": {
                                    "type": "boolean",
                                    "description": "Allow custom answer even with predefined options"
                                }
                            },
                            "required": ["id", "question", "type"]
                        },
                        "description": "List of questions to ask"
                    }
                },
                "required": ["title", "questions"]
            }),
        ));

        // Skill - Load skill files for specialized task guidance
        self.register_with_handler(
            super::handlers::SkillHandler::definition(),
            Arc::new(super::handlers::SkillHandler::new()),
        );

        // Batch - Execute multiple tools in parallel
        // Note: The actual handler is registered in ToolRouter since it needs
        // access to the executor. Here we just register the definition.
        self.register(super::handlers::batch_tool_definition());
    }
}
