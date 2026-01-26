//! Tool execution module - connects to Cortex-core tools.

use std::path::PathBuf;
use std::process::Stdio;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::process::Command;
use tracing::{debug, info};

/// Tool result.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolResult {
    pub success: bool,
    pub output: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<Value>,
}

impl ToolResult {
    pub fn success(output: impl Into<String>) -> Self {
        Self {
            success: true,
            output: output.into(),
            error: None,
            metadata: None,
        }
    }

    pub fn error(error: impl Into<String>) -> Self {
        Self {
            success: false,
            output: String::new(),
            error: Some(error.into()),
            metadata: None,
        }
    }
}

/// Tool definition for API.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolDefinition {
    pub name: String,
    pub description: String,
    pub parameters: Value,
    pub category: String,
}

/// Tool executor - executes tools with proper sandboxing.
#[derive(Debug, Clone)]
pub struct ToolExecutor {
    cwd: PathBuf,
    timeout_secs: u64,
}

impl ToolExecutor {
    pub fn new(cwd: PathBuf) -> Self {
        Self {
            cwd,
            timeout_secs: 60,
        }
    }

    pub fn with_timeout(mut self, secs: u64) -> Self {
        self.timeout_secs = secs;
        self
    }

    /// Execute a tool by name.
    pub async fn execute(&self, name: &str, args: Value) -> ToolResult {
        info!(tool = %name, "Executing tool");
        debug!(args = ?args, "Tool arguments");

        match name {
            "Execute" | "local_shell" => self.execute_shell(args).await,
            "Read" | "read_file" => self.read_file(args).await,
            "Create" | "write_file" => self.write_file(args).await,
            "Edit" | "edit_file" => self.edit_file(args).await,
            "LS" | "list_dir" => self.list_dir(args).await,
            "Grep" | "grep" => self.grep(args).await,
            "Glob" | "glob" => self.glob(args).await,
            "FetchUrl" | "fetch_url" => self.fetch_url(args).await,
            "WebSearch" | "web_search" => self.web_search(args).await,
            "ApplyPatch" | "apply_patch" => self.apply_patch(args).await,
            "TodoWrite" | "todo_write" => self.todo_write(args).await,
            "TodoRead" | "todo_read" => self.todo_read(args).await,
            "MultiEdit" | "multi_edit" => self.multi_edit(args).await,
            "Task" => self.task(args).await,
            "Plan" => self.plan(args).await,
            "Questions" => self.questions(args).await,
            "CreateTerminal" => self.create_terminal(args).await,
            "RunInTerminal" => self.run_in_terminal(args).await,
            "GetTerminalLogs" => self.get_terminal_logs(args).await,
            "ListTerminals" => self.list_terminals(args).await,
            "KillTerminal" => self.kill_terminal(args).await,
            _ => ToolResult::error(format!("Unknown tool: {name}")),
        }
    }

    async fn execute_shell(&self, args: Value) -> ToolResult {
        let command = match args.get("command") {
            Some(Value::String(cmd)) => vec![cmd.clone()],
            Some(Value::Array(arr)) => arr
                .iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect(),
            _ => return ToolResult::error("command is required (string or array)"),
        };

        if command.is_empty() {
            return ToolResult::error("command cannot be empty");
        }

        let cwd = args
            .get("workdir")
            .or_else(|| args.get("cwd"))
            .and_then(|v| v.as_str())
            .map(PathBuf::from)
            .unwrap_or_else(|| self.cwd.clone());

        let timeout = args
            .get("timeout")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(self.timeout_secs);

        // Security: Parse and validate command to prevent injection
        let (program, cmd_args) = if command.len() == 1 {
            // Single string command - parse it safely instead of using sh -c
            match parse_shell_command(&command[0]) {
                Ok((prog, args)) => (prog, args),
                Err(e) => return ToolResult::error(format!("Invalid command: {}", e)),
            }
        } else {
            // Array format is already safe - first element is program, rest are args
            (command[0].clone(), command[1..].to_vec())
        };

        // Security: Validate the program is not a blocked command
        if is_dangerous_command(&program) {
            return ToolResult::error(format!("Blocked dangerous command: {}", program));
        }

        // Security: Validate working directory is within allowed paths
        let cwd = match validate_working_directory(&cwd, &self.cwd) {
            Ok(path) => path,
            Err(e) => return ToolResult::error(format!("Invalid working directory: {}", e)),
        };

        let mut cmd = Command::new(&program);
        cmd.args(&cmd_args)
            .current_dir(&cwd)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        // Clear environment to prevent leaking sensitive vars, then set safe ones
        cmd.env_clear();
        // Set minimal safe environment
        cmd.env(
            "PATH",
            std::env::var("PATH").unwrap_or_else(|_| "/usr/bin:/bin".to_string()),
        );
        cmd.env(
            "HOME",
            std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string()),
        );
        cmd.env(
            "USER",
            std::env::var("USER").unwrap_or_else(|_| "nobody".to_string()),
        );
        cmd.env("LANG", "C.UTF-8");

        let output =
            match tokio::time::timeout(std::time::Duration::from_secs(timeout), cmd.output()).await
            {
                Ok(Ok(output)) => output,
                Ok(Err(e)) => return ToolResult::error(format!("Failed to execute: {e}")),
                Err(_) => return ToolResult::error("Command timed out"),
            };

        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);

        if output.status.success() {
            ToolResult {
                success: true,
                output: stdout.to_string(),
                error: if stderr.is_empty() {
                    None
                } else {
                    Some(stderr.to_string())
                },
                metadata: Some(json!({ "exit_code": 0 })),
            }
        } else {
            ToolResult {
                success: false,
                output: stdout.to_string(),
                error: Some(stderr.to_string()),
                metadata: Some(json!({ "exit_code": output.status.code() })),
            }
        }
    }

    async fn read_file(&self, args: Value) -> ToolResult {
        let path = match args
            .get("file_path")
            .or_else(|| args.get("path"))
            .and_then(|v| v.as_str())
        {
            Some(p) => p,
            None => return ToolResult::error("file_path is required"),
        };

        let full_path = if PathBuf::from(path).is_absolute() {
            PathBuf::from(path)
        } else {
            self.cwd.join(path)
        };

        let offset = args
            .get("offset")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0) as usize;
        let limit = args
            .get("limit")
            .and_then(serde_json::Value::as_u64)
            .map(|l| l as usize);

        // Get file metadata
        let file_meta = tokio::fs::metadata(&full_path).await.ok();
        let file_size = file_meta.as_ref().map(std::fs::Metadata::len).unwrap_or(0);

        // Detect file extension for syntax highlighting hint
        let extension = std::path::Path::new(path)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_string();

        match tokio::fs::read_to_string(&full_path).await {
            Ok(content) => {
                let lines: Vec<&str> = content.lines().collect();
                let total_lines = lines.len();
                let selected: Vec<&str> = lines
                    .into_iter()
                    .skip(offset)
                    .take(limit.unwrap_or(usize::MAX))
                    .collect();
                let shown_lines = selected.len();

                ToolResult {
                    success: true,
                    output: selected.join("\n"),
                    error: None,
                    metadata: Some(json!({
                        "path": path,
                        "filename": std::path::Path::new(path).file_name().and_then(|n| n.to_str()).unwrap_or(""),
                        "extension": extension,
                        "size": file_size,
                        "total_lines": total_lines,
                        "shown_lines": shown_lines,
                        "offset": offset,
                        "truncated": shown_lines < total_lines
                    })),
                }
            }
            Err(e) => ToolResult::error(format!("Failed to read file: {e}")),
        }
    }

    async fn write_file(&self, args: Value) -> ToolResult {
        let path = match args
            .get("file_path")
            .or_else(|| args.get("path"))
            .and_then(|v| v.as_str())
        {
            Some(p) => p,
            None => return ToolResult::error("file_path is required"),
        };

        let content = match args.get("content").and_then(|v| v.as_str()) {
            Some(c) => c,
            None => return ToolResult::error("content is required"),
        };

        let full_path = if PathBuf::from(path).is_absolute() {
            PathBuf::from(path)
        } else {
            self.cwd.join(path)
        };

        // Create parent directories if needed
        if let Some(parent) = full_path.parent()
            && let Err(e) = tokio::fs::create_dir_all(parent).await
        {
            return ToolResult::error(format!("Failed to create directories: {e}"));
        }

        let extension = std::path::Path::new(path)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_string();

        match tokio::fs::write(&full_path, content).await {
            Ok(_) => ToolResult {
                success: true,
                output: format!("Successfully wrote {} bytes to {}", content.len(), path),
                error: None,
                metadata: Some(json!({
                    "path": path,
                    "filename": std::path::Path::new(path).file_name().and_then(|n| n.to_str()).unwrap_or(""),
                    "extension": extension,
                    "size": content.len(),
                    "content_preview": if content.len() > 500 { &content[..500] } else { content }
                })),
            },
            Err(e) => ToolResult::error(format!("Failed to write file: {e}")),
        }
    }

    async fn edit_file(&self, args: Value) -> ToolResult {
        let path = match args.get("file_path").and_then(|v| v.as_str()) {
            Some(p) => p,
            None => return ToolResult::error("file_path is required"),
        };

        let old_str = match args.get("old_str").and_then(|v| v.as_str()) {
            Some(s) => s,
            None => return ToolResult::error("old_str is required"),
        };

        let new_str = match args.get("new_str").and_then(|v| v.as_str()) {
            Some(s) => s,
            None => return ToolResult::error("new_str is required"),
        };

        let change_all = args
            .get("change_all")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);

        let full_path = if PathBuf::from(path).is_absolute() {
            PathBuf::from(path)
        } else {
            self.cwd.join(path)
        };

        let content = match tokio::fs::read_to_string(&full_path).await {
            Ok(c) => c,
            Err(e) => return ToolResult::error(format!("Failed to read file: {e}")),
        };

        if !content.contains(old_str) {
            return ToolResult::error(format!("Could not find the specified text in {path}"));
        }

        let count = content.matches(old_str).count();
        if count > 1 && !change_all {
            return ToolResult::error(format!(
                "Found {count} occurrences. Use change_all=true or provide more context."
            ));
        }

        let new_content = if change_all {
            content.replace(old_str, new_str)
        } else {
            content.replacen(old_str, new_str, 1)
        };

        let extension = std::path::Path::new(path)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_string();

        match tokio::fs::write(&full_path, new_content).await {
            Ok(_) => ToolResult {
                success: true,
                output: format!("Successfully edited {path}"),
                error: None,
                metadata: Some(json!({
                    "path": path,
                    "filename": std::path::Path::new(path).file_name().and_then(|n| n.to_str()).unwrap_or(""),
                    "extension": extension,
                    "old_str": old_str,
                    "new_str": new_str,
                    "occurrences_replaced": if change_all { count } else { 1 }
                })),
            },
            Err(e) => ToolResult::error(format!("Failed to write file: {e}")),
        }
    }

    async fn list_dir(&self, args: Value) -> ToolResult {
        let path = args
            .get("directory_path")
            .or_else(|| args.get("path"))
            .and_then(|v| v.as_str())
            .unwrap_or(".");

        let full_path = if PathBuf::from(path).is_absolute() {
            PathBuf::from(path)
        } else {
            self.cwd.join(path)
        };

        let mut entries = match tokio::fs::read_dir(&full_path).await {
            Ok(d) => d,
            Err(e) => return ToolResult::error(format!("Failed to read directory: {e}")),
        };

        let mut items = Vec::new();
        let mut entries_metadata = Vec::new();

        while let Ok(Some(entry)) = entries.next_entry().await {
            let name = entry.file_name().to_string_lossy().to_string();
            let meta = entry.metadata().await.ok();
            let is_dir = meta
                .as_ref()
                .map(std::fs::Metadata::is_dir)
                .unwrap_or(false);
            let size = meta.as_ref().map(std::fs::Metadata::len).unwrap_or(0);

            let suffix = if is_dir { "/" } else { "" };
            items.push(format!("{name}{suffix}"));

            entries_metadata.push(json!({
                "name": name,
                "type": if is_dir { "directory" } else { "file" },
                "size": size
            }));
        }

        items.sort();
        entries_metadata.sort_by(|a, b| {
            a["name"]
                .as_str()
                .unwrap_or("")
                .cmp(b["name"].as_str().unwrap_or(""))
        });

        ToolResult {
            success: true,
            output: items.join("\n"),
            error: None,
            metadata: Some(json!({
                "path": path,
                "entries": entries_metadata
            })),
        }
    }

    async fn grep(&self, args: Value) -> ToolResult {
        let pattern = match args.get("pattern").and_then(|v| v.as_str()) {
            Some(p) => p,
            None => return ToolResult::error("pattern is required"),
        };

        let path = args.get("path").and_then(|v| v.as_str()).unwrap_or(".");

        let case_insensitive = args
            .get("case_insensitive")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);

        let line_numbers = args
            .get("line_numbers")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);

        let full_path = if PathBuf::from(path).is_absolute() {
            PathBuf::from(path)
        } else {
            self.cwd.join(path)
        };

        // Try ripgrep first, fall back to grep
        let mut cmd_args = vec!["-r"];
        if case_insensitive {
            cmd_args.push("-i");
        }
        if line_numbers {
            cmd_args.push("-n");
        }

        let output = Command::new("rg")
            .args(&cmd_args)
            .arg(pattern)
            .arg(&full_path)
            .output()
            .await;

        match output {
            Ok(output) if output.status.success() || output.status.code() == Some(1) => {
                let stdout = String::from_utf8_lossy(&output.stdout);
                if stdout.is_empty() {
                    ToolResult::success("No matches found")
                } else {
                    ToolResult::success(stdout.to_string())
                }
            }
            _ => {
                // Fall back to grep
                let output = Command::new("grep")
                    .args(&cmd_args)
                    .arg(pattern)
                    .arg(&full_path)
                    .output()
                    .await;

                match output {
                    Ok(output) => {
                        let stdout = String::from_utf8_lossy(&output.stdout);
                        if stdout.is_empty() {
                            ToolResult::success("No matches found")
                        } else {
                            ToolResult::success(stdout.to_string())
                        }
                    }
                    Err(e) => ToolResult::error(format!("Grep failed: {e}")),
                }
            }
        }
    }

    async fn glob(&self, args: Value) -> ToolResult {
        let patterns = match args.get("patterns").and_then(|v| v.as_array()) {
            Some(arr) => arr.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>(),
            None => return ToolResult::error("patterns is required (array of strings)"),
        };

        let folder = args.get("folder").and_then(|v| v.as_str()).unwrap_or(".");

        let full_path = if PathBuf::from(folder).is_absolute() {
            PathBuf::from(folder)
        } else {
            self.cwd.join(folder)
        };

        let mut results = Vec::new();
        for pattern in &patterns {
            let output = Command::new("find")
                .arg(&full_path)
                .args(["-name", pattern])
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
            ToolResult::success("No files found matching the patterns")
        } else {
            ToolResult::success(results.join("\n"))
        }
    }

    async fn fetch_url(&self, args: Value) -> ToolResult {
        let url = match args.get("url").and_then(|v| v.as_str()) {
            Some(u) => u,
            None => return ToolResult::error("url is required"),
        };

        // Comprehensive SSRF protection using Cortex-core security module
        use cortex_engine::security::ssrf::{DEFAULT_MAX_RESPONSE_SIZE, SsrfProtection};

        let ssrf_protection = SsrfProtection::new();

        // Validate URL with comprehensive SSRF checks:
        // 1. Protocol validation (http/https only)
        // 2. Localhost/local domain blocking
        // 3. Private/reserved IP range blocking (10.x, 172.16-31.x, 192.168.x, 169.254.x, etc.)
        // 4. DNS resolution to prevent DNS rebinding attacks
        // 5. IPv6 loopback and link-local blocking
        let validated_url = match ssrf_protection.validate_url(url) {
            Ok(u) => u,
            Err(e) => return ToolResult::error(format!("URL validation failed: {e}")),
        };

        // Create HTTP client with security settings
        let client = match ssrf_protection.create_http_client() {
            Ok(c) => c,
            Err(e) => return ToolResult::error(format!("Failed to create HTTP client: {e}")),
        };

        // Fetch with timeout and size limits
        let response = match client.get(validated_url.as_str()).send().await {
            Ok(r) => r,
            Err(e) => return ToolResult::error(format!("Request failed: {e}")),
        };

        if !response.status().is_success() {
            return ToolResult::error(format!(
                "HTTP error: {} {}",
                response.status().as_u16(),
                response.status().canonical_reason().unwrap_or("Unknown")
            ));
        }

        // Check Content-Length before reading
        if let Some(content_length) = response.content_length()
            && content_length as usize > DEFAULT_MAX_RESPONSE_SIZE
        {
            return ToolResult::error(format!(
                "Response too large: {} bytes exceeds limit of {} bytes",
                content_length, DEFAULT_MAX_RESPONSE_SIZE
            ));
        }

        // Read response with size limit
        let bytes = match response.bytes().await {
            Ok(b) => b,
            Err(e) => return ToolResult::error(format!("Failed to read response: {e}")),
        };

        if bytes.len() > DEFAULT_MAX_RESPONSE_SIZE {
            return ToolResult::error(format!(
                "Response too large: {} bytes exceeds limit of {} bytes",
                bytes.len(),
                DEFAULT_MAX_RESPONSE_SIZE
            ));
        }

        let content = match String::from_utf8(bytes.to_vec()) {
            Ok(s) => s,
            Err(e) => return ToolResult::error(format!("Response is not valid UTF-8: {e}")),
        };

        // Truncate for display if too long
        let truncated = if content.len() > 100_000 {
            format!(
                "{}...\n[Truncated at 100000 chars, full size: {} chars]",
                &content[..100_000],
                content.len()
            )
        } else {
            content
        };

        ToolResult::success(truncated)
    }

    async fn web_search(&self, args: Value) -> ToolResult {
        let query = match args.get("query").and_then(|v| v.as_str()) {
            Some(q) => q,
            None => return ToolResult::error("query is required"),
        };

        // Simple URL encoding
        let encoded: String = query
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                    c.to_string()
                } else if c == ' ' {
                    "+".to_string()
                } else {
                    format!("%{:02X}", c as u8)
                }
            })
            .collect();

        let url = format!("https://duckduckgo.com/html/?q={encoded}");

        let output = Command::new("curl")
            .args(["-s", "-L", "--max-time", "30", &url])
            .output()
            .await;

        match output {
            Ok(output) => {
                let html = String::from_utf8_lossy(&output.stdout);
                // Simple extraction of text
                let truncated = if html.len() > 10_000 {
                    &html[..10_000]
                } else {
                    &html
                };
                ToolResult::success(format!("Search results for: {query}\n{truncated}"))
            }
            Err(e) => ToolResult::error(format!("Web search failed: {e}")),
        }
    }

    async fn apply_patch(&self, args: Value) -> ToolResult {
        let patch = match args.get("patch").and_then(|v| v.as_str()) {
            Some(p) => p,
            None => return ToolResult::error("patch is required"),
        };

        // Write patch to temp file
        let temp_path =
            std::env::temp_dir().join(format!("Cortex-patch-{}.diff", uuid::Uuid::new_v4()));

        if let Err(e) = tokio::fs::write(&temp_path, patch).await {
            return ToolResult::error(format!("Failed to write patch: {e}"));
        }

        let output = Command::new("patch")
            .args(["-p1", "-i"])
            .arg(&temp_path)
            .current_dir(&self.cwd)
            .output()
            .await;

        // Cleanup
        let _ = tokio::fs::remove_file(&temp_path).await;

        match output {
            Ok(output) if output.status.success() => {
                ToolResult::success(String::from_utf8_lossy(&output.stdout).to_string())
            }
            Ok(output) => ToolResult {
                success: false,
                output: String::from_utf8_lossy(&output.stdout).to_string(),
                error: Some(String::from_utf8_lossy(&output.stderr).to_string()),
                metadata: None,
            },
            Err(e) => ToolResult::error(format!("Patch failed: {e}")),
        }
    }

    async fn todo_write(&self, args: Value) -> ToolResult {
        // Accept either string format or structured format
        let todos_str = if let Some(s) = args.get("todos").and_then(|v| v.as_str()) {
            // String format: "1. [completed] Task one\n2. [in_progress] Task two"
            s.to_string()
        } else if let Some(arr) = args.get("todos").and_then(|v| v.as_array()) {
            // Array format
            let mut output = String::new();
            for todo in arr {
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

                let status_marker = match status {
                    "completed" => "[completed]",
                    "in_progress" => "[in_progress]",
                    _ => "[pending]",
                };
                let priority_marker = match priority {
                    "high" => "[high]",
                    "low" => "[low]",
                    _ => "[medium]",
                };
                output.push_str(&format!(
                    "{id}. {status_marker} {priority_marker} {content}\n"
                ));
            }
            output
        } else {
            return ToolResult::error("todos is required (string or array)");
        };

        ToolResult::success(format!("TODO List Updated\n\n{todos_str}"))
    }

    async fn todo_read(&self, _args: Value) -> ToolResult {
        ToolResult::success("No persistent todos (stateless execution)")
    }

    async fn multi_edit(&self, args: Value) -> ToolResult {
        let edits = match args.get("edits").and_then(|v| v.as_array()) {
            Some(arr) => arr,
            None => return ToolResult::error("edits array is required"),
        };

        let mut results = Vec::new();

        for edit in edits {
            let file_path = match edit.get("file_path").and_then(|v| v.as_str()) {
                Some(p) => p,
                None => {
                    results.push("Error: file_path missing".to_string());
                    continue;
                }
            };

            let old_str = match edit.get("old_str").and_then(|v| v.as_str()) {
                Some(s) => s,
                None => {
                    results.push(format!("Error: old_str missing for {file_path}"));
                    continue;
                }
            };

            let new_str = match edit.get("new_str").and_then(|v| v.as_str()) {
                Some(s) => s,
                None => {
                    results.push(format!("Error: new_str missing for {file_path}"));
                    continue;
                }
            };

            let result = self
                .edit_file(json!({
                    "file_path": file_path,
                    "old_str": old_str,
                    "new_str": new_str
                }))
                .await;

            if result.success {
                results.push(format!("OK: {file_path}"));
            } else {
                results.push(format!(
                    "Error: {} - {}",
                    file_path,
                    result.error.unwrap_or_default()
                ));
            }
        }

        ToolResult::success(results.join("\n"))
    }

    async fn task(&self, _args: Value) -> ToolResult {
        // Task tool is for spawning subagents - not supported in container
        ToolResult::error("Task tool (subagents) not available in container mode")
    }

    async fn plan(&self, args: Value) -> ToolResult {
        // Plan tool returns the plan data as JSON for frontend to display
        // The frontend will show accept/reject buttons
        let title = args
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("Implementation Plan");
        let description = args
            .get("description")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let tasks = args.get("tasks").cloned().unwrap_or(json!([]));
        let estimate = args
            .get("estimated_changes")
            .and_then(|v| v.as_str())
            .unwrap_or("");

        let plan_data = json!({
            "type": "plan",
            "title": title,
            "description": description,
            "tasks": tasks,
            "estimated_changes": estimate,
            "status": "pending_approval"
        });

        ToolResult {
            success: true,
            output: serde_json::to_string_pretty(&plan_data).unwrap_or_default(),
            error: None,
            metadata: Some(plan_data),
        }
    }

    async fn questions(&self, args: Value) -> ToolResult {
        // Questions tool returns questions data for frontend to display as a form
        let title = args
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("Questions");
        let description = args
            .get("description")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let questions = args.get("questions").cloned().unwrap_or(json!([]));

        let questions_data = json!({
            "type": "questions",
            "title": title,
            "description": description,
            "questions": questions,
            "status": "pending_answers"
        });

        ToolResult {
            success: true,
            output: serde_json::to_string_pretty(&questions_data).unwrap_or_default(),
            error: None,
            metadata: Some(questions_data),
        }
    }

    async fn create_terminal(&self, args: Value) -> ToolResult {
        let name = args
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("Terminal")
            .to_string();
        let cwd = args
            .get("cwd")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| self.cwd.to_string_lossy().to_string());

        use cortex_engine::tools::handlers::get_terminal_manager;
        let manager = get_terminal_manager();
        let manager = manager.read().await;

        match manager.create_terminal(name.clone(), cwd.clone()).await {
            Ok(info) => {
                let output = format!("Created terminal '{}' (ID: {})", info.name, info.id);
                ToolResult {
                    success: true,
                    output,
                    error: None,
                    metadata: Some(json!({
                        "type": "terminal_created",
                        "terminal_id": info.id,
                        "name": info.name,
                        "cwd": info.cwd,
                        "status": "running"
                    })),
                }
            }
            Err(e) => ToolResult::error(format!("Failed to create terminal: {}", e)),
        }
    }

    async fn run_in_terminal(&self, args: Value) -> ToolResult {
        let terminal_id = match args.get("terminal_id").and_then(|v| v.as_str()) {
            Some(id) => id,
            None => return ToolResult::error("terminal_id is required"),
        };
        let command = match args.get("command").and_then(|v| v.as_str()) {
            Some(cmd) => cmd,
            None => return ToolResult::error("command is required"),
        };

        use cortex_engine::tools::handlers::get_terminal_manager;
        let manager = get_terminal_manager();
        let manager = manager.read().await;

        match manager.run_command(terminal_id, command).await {
            Ok(()) => ToolResult::success(format!("Command sent: {}", command)),
            Err(e) => ToolResult::error(format!("Failed: {}", e)),
        }
    }

    async fn get_terminal_logs(&self, args: Value) -> ToolResult {
        let terminal_id = match args.get("terminal_id").and_then(|v| v.as_str()) {
            Some(id) => id,
            None => return ToolResult::error("terminal_id is required"),
        };
        let tail = args
            .get("tail")
            .and_then(|v| v.as_u64())
            .map(|n| n as usize)
            .unwrap_or(100);

        use cortex_engine::tools::handlers::get_terminal_manager;
        let manager = get_terminal_manager();
        let manager = manager.read().await;

        match manager.get_logs(terminal_id, Some(tail)).await {
            Ok(logs) => {
                let output = logs
                    .iter()
                    .map(|l| format!("[{}] {}", l.stream, l.content))
                    .collect::<Vec<_>>()
                    .join("\n");
                ToolResult {
                    success: true,
                    output: if output.is_empty() {
                        "No logs".to_string()
                    } else {
                        output
                    },
                    error: None,
                    metadata: Some(json!({ "logs": logs, "count": logs.len() })),
                }
            }
            Err(e) => ToolResult::error(format!("Failed: {}", e)),
        }
    }

    async fn list_terminals(&self, _args: Value) -> ToolResult {
        use cortex_engine::tools::handlers::get_terminal_manager;
        let manager = get_terminal_manager();
        let manager = manager.read().await;

        let terminals = manager.list_terminals().await;

        if terminals.is_empty() {
            return ToolResult::success("No background terminals");
        }

        let output = terminals
            .iter()
            .map(|t| format!("• {} ({}) - {:?}", t.name, t.id, t.status))
            .collect::<Vec<_>>()
            .join("\n");

        ToolResult {
            success: true,
            output,
            error: None,
            metadata: Some(json!({ "terminals": terminals })),
        }
    }

    async fn kill_terminal(&self, args: Value) -> ToolResult {
        let terminal_id = match args.get("terminal_id").and_then(|v| v.as_str()) {
            Some(id) => id,
            None => return ToolResult::error("terminal_id is required"),
        };

        use cortex_engine::tools::handlers::get_terminal_manager;
        let manager = get_terminal_manager();
        let manager = manager.read().await;

        match manager.kill_terminal(terminal_id).await {
            Ok(()) => ToolResult::success(format!("Terminal {} killed", terminal_id)),
            Err(e) => ToolResult::error(format!("Failed: {}", e)),
        }
    }
}

/// Get all tool definitions.
pub fn get_tool_definitions() -> Vec<ToolDefinition> {
    vec![
        ToolDefinition {
            name: "Execute".to_string(),
            description: "Execute a shell command on the local system".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "command": {
                        "oneOf": [
                            { "type": "string" },
                            { "type": "array", "items": { "type": "string" } }
                        ],
                        "description": "Command to execute (string or array of args)"
                    },
                    "workdir": {
                        "type": "string",
                        "description": "Working directory"
                    },
                    "timeout": {
                        "type": "integer",
                        "description": "Timeout in seconds"
                    }
                },
                "required": ["command"]
            }),
            category: "execution".to_string(),
        },
        ToolDefinition {
            name: "Read".to_string(),
            description: "Read the contents of a file".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "file_path": {
                        "type": "string",
                        "description": "Path to the file to read"
                    },
                    "offset": {
                        "type": "integer",
                        "description": "Line offset to start reading from"
                    },
                    "limit": {
                        "type": "integer",
                        "description": "Maximum number of lines to read"
                    }
                },
                "required": ["file_path"]
            }),
            category: "filesystem".to_string(),
        },
        ToolDefinition {
            name: "Create".to_string(),
            description: "Create a new file with content".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "file_path": {
                        "type": "string",
                        "description": "Path for the new file"
                    },
                    "content": {
                        "type": "string",
                        "description": "Content to write"
                    }
                },
                "required": ["file_path", "content"]
            }),
            category: "filesystem".to_string(),
        },
        ToolDefinition {
            name: "Edit".to_string(),
            description: "Edit a file by finding and replacing text".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "file_path": {
                        "type": "string",
                        "description": "Path to the file to edit"
                    },
                    "old_str": {
                        "type": "string",
                        "description": "Text to find"
                    },
                    "new_str": {
                        "type": "string",
                        "description": "Text to replace with"
                    },
                    "change_all": {
                        "type": "boolean",
                        "description": "Replace all occurrences"
                    }
                },
                "required": ["file_path", "old_str", "new_str"]
            }),
            category: "filesystem".to_string(),
        },
        ToolDefinition {
            name: "LS".to_string(),
            description: "List directory contents".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "directory_path": {
                        "type": "string",
                        "description": "Path to directory"
                    }
                },
                "required": []
            }),
            category: "filesystem".to_string(),
        },
        ToolDefinition {
            name: "Grep".to_string(),
            description: "Search file contents for a pattern".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "pattern": {
                        "type": "string",
                        "description": "Search pattern"
                    },
                    "path": {
                        "type": "string",
                        "description": "Path to search in"
                    },
                    "case_insensitive": {
                        "type": "boolean",
                        "description": "Case insensitive search"
                    },
                    "line_numbers": {
                        "type": "boolean",
                        "description": "Show line numbers"
                    }
                },
                "required": ["pattern"]
            }),
            category: "search".to_string(),
        },
        ToolDefinition {
            name: "Glob".to_string(),
            description: "Find files matching glob patterns".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "patterns": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Glob patterns to match"
                    },
                    "folder": {
                        "type": "string",
                        "description": "Directory to search in"
                    }
                },
                "required": ["patterns"]
            }),
            category: "search".to_string(),
        },
        ToolDefinition {
            name: "FetchUrl".to_string(),
            description: "Fetch content from a URL".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "url": {
                        "type": "string",
                        "description": "URL to fetch"
                    }
                },
                "required": ["url"]
            }),
            category: "web".to_string(),
        },
        ToolDefinition {
            name: "WebSearch".to_string(),
            description: "Search the web".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "query": {
                        "type": "string",
                        "description": "Search query"
                    }
                },
                "required": ["query"]
            }),
            category: "web".to_string(),
        },
        ToolDefinition {
            name: "ApplyPatch".to_string(),
            description: "Apply a unified diff patch".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "patch": {
                        "type": "string",
                        "description": "Unified diff patch content"
                    }
                },
                "required": ["patch"]
            }),
            category: "filesystem".to_string(),
        },
        ToolDefinition {
            name: "TodoWrite".to_string(),
            description: "Draft and maintain a structured todo list for tracking multi-step work"
                .to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "todos": {
                        "oneOf": [
                            {
                                "type": "string",
                                "description": "The todo list as a numbered string with status markers. Format: '1. [completed] Task\\n2. [in_progress] Task\\n3. [pending] Task'"
                            },
                            {
                                "type": "array",
                                "items": {
                                    "type": "object",
                                    "properties": {
                                        "id": { "type": "string" },
                                        "content": { "type": "string" },
                                        "status": { "type": "string", "enum": ["pending", "in_progress", "completed"] },
                                        "priority": { "type": "string", "enum": ["high", "medium", "low"] }
                                    },
                                    "required": ["id", "content", "status"]
                                },
                                "description": "Array of todo items"
                            }
                        ]
                    }
                },
                "required": ["todos"]
            }),
            category: "planning".to_string(),
        },
        ToolDefinition {
            name: "TodoRead".to_string(),
            description: "Read the current todo list".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {},
                "required": []
            }),
            category: "planning".to_string(),
        },
        ToolDefinition {
            name: "MultiEdit".to_string(),
            description: "Apply multiple edits to files in a single operation".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "edits": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "file_path": { "type": "string" },
                                "old_str": { "type": "string" },
                                "new_str": { "type": "string" }
                            },
                            "required": ["file_path", "old_str", "new_str"]
                        },
                        "description": "Array of edit operations"
                    }
                },
                "required": ["edits"]
            }),
            category: "filesystem".to_string(),
        },
        ToolDefinition {
            name: "Questions".to_string(),
            description: "Ask the user a series of questions to gather requirements. Each question can have predefined options or allow free text input.".to_string(),
            parameters: json!({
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
                                "id": { "type": "string" },
                                "question": { "type": "string" },
                                "type": {
                                    "type": "string",
                                    "enum": ["single", "multiple", "text", "number"],
                                    "description": "single=radio, multiple=checkbox, text=free input, number=numeric input"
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
                                                "description": "Whether this option should be pre-selected (recommended)"
                                            }
                                        },
                                        "required": ["value", "label"]
                                    },
                                    "description": "Predefined options for single/multiple choice"
                                },
                                "placeholder": { "type": "string" },
                                "required": { "type": "boolean" },
                                "allow_custom": {
                                    "type": "boolean",
                                    "description": "Allow user to type custom answer even with predefined options"
                                }
                            },
                            "required": ["id", "question", "type"]
                        }
                    }
                },
                "required": ["title", "questions"]
            }),
            category: "workflow".to_string(),
        },
        ToolDefinition {
            name: "Plan".to_string(),
            description: "Present an implementation plan for user approval before coding. Use this to outline approach, list tasks, and get confirmation.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "title": {
                        "type": "string",
                        "description": "Short title for the plan"
                    },
                    "description": {
                        "type": "string",
                        "description": "Detailed description of what will be implemented and how"
                    },
                    "tasks": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "id": { "type": "string" },
                                "title": { "type": "string" },
                                "description": { "type": "string" },
                                "status": { 
                                    "type": "string",
                                    "enum": ["pending", "in_progress", "completed"]
                                }
                            },
                            "required": ["id", "title"]
                        },
                        "description": "List of tasks to complete"
                    },
                    "estimated_changes": {
                        "type": "string",
                        "description": "Brief estimate of scope (e.g., 'Small: ~50 lines', 'Medium: ~200 lines')"
                    }
                },
                "required": ["title", "description", "tasks"]
            }),
            category: "workflow".to_string(),
        },
    ]
}

// ============================================================================
// Security Helper Functions
// ============================================================================

/// Parse a shell command string into program and arguments safely.
/// Does NOT use sh -c to prevent command injection via shell metacharacters.
fn parse_shell_command(command: &str) -> Result<(String, Vec<String>), String> {
    let trimmed = command.trim();
    if trimmed.is_empty() {
        return Err("Empty command".to_string());
    }

    // Check for dangerous shell metacharacters that indicate injection attempts
    let dangerous_patterns = [
        "$(", "`", // Command substitution
        "&&", "||", // Command chaining
        ";",  // Command separator
        "|",  // Piping
        ">", ">>", "<", // Redirection
        "&", // Background execution
        "\n", "\r", // Newlines
        "\\", // Escape sequences
    ];

    for pattern in &dangerous_patterns {
        if trimmed.contains(pattern) {
            return Err(format!(
                "Command contains potentially dangerous character sequence: '{}'",
                pattern
            ));
        }
    }

    // Simple tokenization by whitespace (handles basic cases)
    // For quoted strings, we need more sophisticated parsing
    let tokens = tokenize_command(trimmed)?;

    if tokens.is_empty() {
        return Err("No command tokens found".to_string());
    }

    let program = tokens[0].clone();
    let args = tokens[1..].to_vec();

    Ok((program, args))
}

/// Simple command tokenizer that handles single and double quotes.
fn tokenize_command(input: &str) -> Result<Vec<String>, String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_single_quote = false;
    let mut in_double_quote = false;

    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];

        match c {
            '\'' if !in_double_quote => {
                in_single_quote = !in_single_quote;
            }
            '"' if !in_single_quote => {
                in_double_quote = !in_double_quote;
            }
            ' ' | '\t' if !in_single_quote && !in_double_quote => {
                if !current.is_empty() {
                    tokens.push(current.clone());
                    current.clear();
                }
            }
            _ => {
                current.push(c);
            }
        }
        i += 1;
    }

    if in_single_quote || in_double_quote {
        return Err("Unclosed quote in command".to_string());
    }

    if !current.is_empty() {
        tokens.push(current);
    }

    Ok(tokens)
}

/// Check if a command is potentially dangerous.
fn is_dangerous_command(program: &str) -> bool {
    // Extract just the program name (in case of full path)
    let program_name = std::path::Path::new(program)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(program);

    // List of dangerous commands that should be blocked
    let blocked_commands = [
        "rm",           // File deletion
        "rmdir",        // Directory deletion
        "mkfs",         // Filesystem formatting
        "dd",           // Direct disk access
        "format",       // Windows format
        "del",          // Windows delete
        "shutdown",     // System shutdown
        "reboot",       // System reboot
        "halt",         // System halt
        "poweroff",     // Power off
        "init",         // Init system
        "systemctl",    // System control
        "service",      // Service control
        "chmod",        // Permission changes (dangerous with recursive)
        "chown",        // Ownership changes
        "passwd",       // Password changes
        "useradd",      // User management
        "userdel",      // User deletion
        "groupadd",     // Group management
        "groupdel",     // Group deletion
        "sudo",         // Privilege escalation
        "su",           // Switch user
        "doas",         // OpenBSD privilege escalation
        "pkexec",       // PolicyKit execution
        "nc",           // Netcat (network tool)
        "ncat",         // Nmap netcat
        "netcat",       // Network tool
        "telnet",       // Telnet client
        "ssh",          // SSH client (could tunnel out)
        "scp",          // Secure copy
        "sftp",         // Secure FTP
        "ftp",          // FTP client
        "wget",         // Web download (could exfiltrate)
        "curl",         // HTTP client (allow in some contexts, block for security)
        "python",       // Can execute arbitrary code
        "python3",      // Can execute arbitrary code
        "perl",         // Can execute arbitrary code
        "ruby",         // Can execute arbitrary code
        "node",         // Can execute arbitrary code
        "php",          // Can execute arbitrary code
        "bash",         // Shell (injection vector)
        "sh",           // Shell (injection vector)
        "zsh",          // Shell (injection vector)
        "fish",         // Shell (injection vector)
        "csh",          // Shell (injection vector)
        "tcsh",         // Shell (injection vector)
        "ksh",          // Shell (injection vector)
        "dash",         // Shell (injection vector)
        "eval",         // Evaluate code
        "exec",         // Execute
        "source",       // Source file
        ".",            // Source file shorthand
        "crontab",      // Scheduled tasks
        "at",           // Scheduled tasks
        "nohup",        // Background process
        "screen",       // Terminal multiplexer
        "tmux",         // Terminal multiplexer
        "kill",         // Process termination
        "killall",      // Process termination
        "pkill",        // Process termination
        "mount",        // Mount filesystems
        "umount",       // Unmount filesystems
        "fdisk",        // Disk partitioning
        "parted",       // Disk partitioning
        "iptables",     // Firewall
        "nft",          // Nftables firewall
        "ufw",          // Ubuntu firewall
        "firewall-cmd", // Firewalld
    ];

    blocked_commands.contains(&program_name.to_lowercase().as_str())
}

/// Validate and resolve working directory.
fn validate_working_directory(requested: &PathBuf, base: &PathBuf) -> Result<PathBuf, String> {
    // Canonicalize paths to resolve symlinks and ..
    let base_canonical = base
        .canonicalize()
        .map_err(|e| format!("Cannot resolve base path: {}", e))?;

    // If the requested path is relative, join it with base
    let full_path = if requested.is_absolute() {
        requested.clone()
    } else {
        base.join(requested)
    };

    let requested_canonical = full_path
        .canonicalize()
        .map_err(|e| format!("Cannot resolve requested path: {}", e))?;

    // Check that the requested path is within or equal to the base path
    // This prevents directory traversal attacks
    if !requested_canonical.starts_with(&base_canonical) {
        return Err(format!(
            "Working directory '{}' is outside allowed base '{}'",
            requested_canonical.display(),
            base_canonical.display()
        ));
    }

    Ok(requested_canonical)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[cfg_attr(windows, ignore)] // echo behaves differently on Windows
    async fn test_execute_shell() {
        let executor = ToolExecutor::new(std::env::current_dir().unwrap());
        let result = executor
            .execute("Execute", json!({ "command": "echo hello" }))
            .await;
        assert!(result.success);
        assert!(result.output.contains("hello"));
    }

    #[tokio::test]
    async fn test_list_dir() {
        let executor = ToolExecutor::new(std::env::current_dir().unwrap());
        let result = executor
            .execute("LS", json!({ "directory_path": "." }))
            .await;
        assert!(result.success);
        assert!(!result.output.is_empty());
    }

    #[test]
    fn test_parse_shell_command_simple() {
        let (prog, args) = parse_shell_command("echo hello").unwrap();
        assert_eq!(prog, "echo");
        assert_eq!(args, vec!["hello"]);
    }

    #[test]
    fn test_parse_shell_command_rejects_injection() {
        assert!(parse_shell_command("echo hello; rm -rf /").is_err());
        assert!(parse_shell_command("echo $(whoami)").is_err());
        assert!(parse_shell_command("echo `id`").is_err());
        assert!(parse_shell_command("cat /etc/passwd | grep root").is_err());
        assert!(parse_shell_command("echo hello && cat /etc/passwd").is_err());
    }

    #[test]
    fn test_is_dangerous_command() {
        assert!(is_dangerous_command("rm"));
        assert!(is_dangerous_command("/bin/rm"));
        assert!(is_dangerous_command("sudo"));
        assert!(is_dangerous_command("bash"));
        assert!(!is_dangerous_command("ls"));
        assert!(!is_dangerous_command("cat"));
        assert!(!is_dangerous_command("grep"));
    }

    #[test]
    fn test_tokenize_command_with_quotes() {
        let tokens = tokenize_command("echo 'hello world'").unwrap();
        assert_eq!(tokens, vec!["echo", "hello world"]);

        let tokens = tokenize_command("echo \"hello world\"").unwrap();
        assert_eq!(tokens, vec!["echo", "hello world"]);
    }
}
