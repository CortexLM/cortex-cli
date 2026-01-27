//! REST API routes and handlers.

use std::path::Component;
use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{delete, get, post},
};
use cortex_common::normalize_path as normalize_path_util;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::mdns::{DiscoveredServer, MdnsDiscovery};
use crate::state::{AppState, CreateSessionOptions, SessionMessage, SessionStatus};

// ============================================================================
// Path Traversal Protection
// ============================================================================

/// Normalizes a path by resolving `.` and `..` components without filesystem access.
fn normalize_path(path: &std::path::Path) -> std::path::PathBuf {
    normalize_path_util(path)
}

/// Validates that a path is safe for file operations.
/// Prevents path traversal attacks by canonicalizing and checking against allowed roots.
fn validate_path_safe(path: &std::path::Path) -> Result<std::path::PathBuf, String> {
    let normalized = normalize_path(path);

    // Get canonical path if it exists
    let canonical = if path.exists() {
        path.canonicalize()
            .map_err(|e| format!("Failed to canonicalize path: {}", e))?
    } else {
        // For non-existent paths, check if parent exists
        if let Some(parent) = normalized.parent() {
            if parent.exists() {
                let canonical_parent = parent
                    .canonicalize()
                    .map_err(|e| format!("Failed to canonicalize parent: {}", e))?;
                let file_name = normalized
                    .file_name()
                    .ok_or_else(|| "Invalid file name".to_string())?;
                canonical_parent.join(file_name)
            } else {
                normalized.clone()
            }
        } else {
            normalized.clone()
        }
    };

    // Validate against allowed roots
    let allowed_roots = get_allowed_roots();
    let is_within_allowed = allowed_roots.iter().any(|root| {
        if let Ok(canonical_root) = root.canonicalize() {
            canonical.starts_with(&canonical_root)
        } else {
            canonical.starts_with(root)
        }
    });

    if !is_within_allowed {
        return Err(format!(
            "Path '{}' is outside allowed directories",
            path.display()
        ));
    }

    // Check symlinks for existing paths
    if path.exists() {
        if let Ok(metadata) = std::fs::symlink_metadata(path) {
            if metadata.file_type().is_symlink() {
                if let Ok(target) = std::fs::read_link(path) {
                    let absolute_target = if target.is_absolute() {
                        target
                    } else {
                        path.parent().map(|p| p.join(&target)).unwrap_or(target)
                    };

                    let target_canonical = if absolute_target.exists() {
                        absolute_target
                            .canonicalize()
                            .map_err(|e| format!("Failed to canonicalize symlink target: {}", e))?
                    } else {
                        normalize_path(&absolute_target)
                    };

                    let target_is_safe = allowed_roots.iter().any(|root| {
                        if let Ok(canonical_root) = root.canonicalize() {
                            target_canonical.starts_with(&canonical_root)
                        } else {
                            target_canonical.starts_with(root)
                        }
                    });

                    if !target_is_safe {
                        return Err(format!(
                            "Symlink '{}' points outside allowed directories",
                            path.display()
                        ));
                    }
                }
            }
        }
    }

    Ok(canonical)
}

/// Get allowed root directories for file operations.
fn get_allowed_roots() -> Vec<std::path::PathBuf> {
    let mut roots = Vec::new();

    // Home directory
    if let Some(home) = dirs::home_dir() {
        roots.push(home);
    }

    // Documents directory
    if let Some(docs) = dirs::document_dir() {
        roots.push(docs);
    }

    // Temp directory
    roots.push(std::env::temp_dir());

    // Current working directory
    if let Ok(cwd) = std::env::current_dir() {
        roots.push(cwd);
    }

    // On Windows, allow all drives
    #[cfg(windows)]
    {
        for letter in b'A'..=b'Z' {
            let drive = format!("{}:\\", letter as char);
            let path = std::path::PathBuf::from(&drive);
            if path.exists() {
                roots.push(path);
            }
        }
    }

    // On Unix, allow common dev paths
    #[cfg(unix)]
    {
        let unix_paths = ["/home", "/Users", "/tmp", "/var/tmp", "/workspace"];
        for p in unix_paths {
            let path = std::path::PathBuf::from(p);
            if path.exists() {
                roots.push(path);
            }
        }
    }

    roots
}

/// Validate a path for write operations (more restrictive).
fn validate_path_for_write(path: &std::path::Path) -> Result<std::path::PathBuf, String> {
    let normalized = normalize_path(path);

    // Forbid writing to system paths
    let forbidden_prefixes: &[&str] = if cfg!(windows) {
        &[
            "C:\\Windows",
            "C:\\Program Files",
            "C:\\Program Files (x86)",
        ]
    } else {
        &[
            "/bin",
            "/sbin",
            "/usr/bin",
            "/usr/sbin",
            "/etc",
            "/var/log",
            "/boot",
        ]
    };

    let path_str = normalized.to_string_lossy().to_lowercase();
    for prefix in forbidden_prefixes {
        if path_str.starts_with(&prefix.to_lowercase()) {
            return Err(format!(
                "Writing to system directory '{}' is not allowed",
                path.display()
            ));
        }
    }

    validate_path_safe(path)
}

/// Validate a path for delete operations (most restrictive).
fn validate_path_for_delete(path: &std::path::Path) -> Result<std::path::PathBuf, String> {
    let validated = validate_path_for_write(path)?;
    let normalized = normalize_path(path);

    // Prevent deletion of home directory
    if let Some(home) = dirs::home_dir() {
        if normalized == home || validated == home {
            return Err("Cannot delete home directory".to_string());
        }
    }

    // Prevent deletion of root directories
    if normalized.parent().is_none() || normalized.as_os_str().is_empty() {
        return Err("Cannot delete root directory".to_string());
    }

    Ok(validated)
}

/// Create the API routes.
pub fn routes() -> Router<Arc<AppState>> {
    Router::new()
        // Health and metrics
        .route("/health", get(health_check))
        .route("/metrics", get(get_metrics))
        // mDNS Discovery
        .route("/discover", get(discover_servers))
        // Port proxy (for dev servers)
        .route("/ports", get(list_open_ports))
        .route("/proxy/:port", get(proxy_to_port))
        .route("/proxy/:port/*path", get(proxy_to_port_path))
        // Sessions
        .route("/sessions", post(create_session))
        .route("/sessions", get(list_sessions))
        .route("/sessions/:id", get(get_session))
        .route("/sessions/:id", delete(delete_session))
        .route("/sessions/:id/messages", post(send_message))
        .route("/sessions/:id/messages", get(list_messages))
        // Models
        .route("/models", get(list_models))
        .route("/models/:id", get(get_model))
        // Completions (OpenAI-compatible)
        .route("/chat/completions", post(chat_completions))
        // Tools
        .route("/tools", get(list_tools))
        .route("/tools/:name/execute", post(execute_tool))
        // File Explorer
        .route("/files", post(list_files))
        .route("/files/tree", get(get_file_tree))
        .route("/files/read", post(read_file))
        .route("/files/write", post(write_file))
        .route("/files/delete", post(delete_file))
        .route("/files/mkdir", post(create_directory))
        .route("/files/rename", post(rename_file))
        .route("/files/watch", get(watch_files))
        // Custom agents
        .route("/agents", get(list_agents))
        .route("/agents", post(create_agent))
        .route("/agents/builtin", get(list_builtin_agents))
        .route("/agents/import", post(import_agent))
        .route("/agents/generate-prompt", post(generate_agent_prompt))
        .route("/agents/:name", get(get_agent))
        .route("/agents/:name", axum::routing::put(update_agent))
        .route("/agents/:name", delete(delete_agent))
        // Stored sessions (persistent)
        .route("/stored-sessions", get(list_stored_sessions))
        .route("/stored-sessions/:id", get(get_stored_session))
        .route("/stored-sessions/:id", delete(delete_stored_session))
        .route("/stored-sessions/:id/history", get(get_session_history))
        // Terminals (background processes)
        .route("/terminals", get(list_terminals))
        .route("/terminals/:id/logs", get(get_terminal_logs))
        // Search
        .route("/search", get(search_project))
        // Git
        .route("/git/status", get(git_status))
        .route("/git/branch", get(git_branch))
        .route("/git/branches", get(git_branches))
        .route("/git/diff", get(git_diff))
        .route("/git/blame", get(git_blame))
        .route("/git/log", get(git_log))
        .route("/git/stage", post(git_stage))
        .route("/git/unstage", post(git_unstage))
        .route("/git/stage-all", post(git_stage_all))
        .route("/git/unstage-all", post(git_unstage_all))
        .route("/git/commit", post(git_commit))
        .route("/git/checkout", post(git_checkout))
        .route("/git/push", post(git_push))
        .route("/git/pull", post(git_pull))
        .route("/git/fetch", post(git_fetch))
        .route("/git/discard", post(git_discard))
        .route("/git/branch/create", post(git_create_branch))
        .route("/git/branch/delete", post(git_delete_branch))
        .route("/git/merge", post(git_merge))
        .route("/git/stash/list", get(git_stash_list))
        .route("/git/stash/create", post(git_stash_create))
        .route("/git/stash/apply", post(git_stash_apply))
        .route("/git/stash/pop", post(git_stash_pop))
        .route("/git/stash/drop", post(git_stash_drop))
        // AI endpoints
        .route("/ai/inline", post(ai_inline))
        .route("/ai/predict", post(ai_predict))
}

// ============================================================================
// Health and Metrics
// ============================================================================

/// Health check response.
#[derive(Debug, Serialize)]
pub struct HealthResponse {
    pub status: String,
    pub version: String,
    pub uptime_seconds: u64,
}

/// Health check endpoint.
async fn health_check(State(state): State<Arc<AppState>>) -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "healthy".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        uptime_seconds: state.uptime().as_secs(),
    })
}

/// Get metrics.
async fn get_metrics(State(state): State<Arc<AppState>>) -> Json<crate::state::MetricsSnapshot> {
    Json(state.get_metrics().await)
}

// ============================================================================
// mDNS Discovery
// ============================================================================

/// Query parameters for service discovery.
#[derive(Debug, Deserialize)]
pub struct DiscoverQuery {
    /// Timeout in seconds for discovery (default: 3 seconds, max: 30 seconds).
    #[serde(default = "default_discover_timeout")]
    pub timeout: u64,
}

fn default_discover_timeout() -> u64 {
    3
}

/// Discovery response.
#[derive(Debug, Serialize)]
pub struct DiscoverResponse {
    /// List of discovered Cortex servers on the network.
    pub servers: Vec<DiscoveredServer>,
    /// Number of servers found.
    pub count: usize,
    /// Time taken for discovery in milliseconds.
    pub duration_ms: u64,
}

/// Discover Cortex servers on the local network using mDNS/Bonjour.
///
/// This endpoint scans the local network for other Cortex servers
/// that have mDNS publishing enabled.
///
/// Query parameters:
/// - `timeout`: Discovery timeout in seconds (default: 3, max: 30)
///
/// Example response:
/// ```json
/// {
///   "servers": [
///     {
///       "name": "cortex-8080",
///       "fullname": "cortex-8080._cortex._tcp.local.",
///       "host": "mycomputer.local.",
///       "port": 8080,
///       "addresses": ["192.168.1.100"],
///       "properties": {
///         "version": "0.1.0",
///         "api": "v1",
///         "path": "/"
///       },
///       "discovered_at": 1704326400000
///     }
///   ],
///   "count": 1,
///   "duration_ms": 3012
/// }
/// ```
async fn discover_servers(
    State(state): State<Arc<AppState>>,
    Query(query): Query<DiscoverQuery>,
) -> AppResult<Json<DiscoverResponse>> {
    use std::time::{Duration, Instant};

    // Cap the timeout at 30 seconds
    let timeout_secs = query.timeout.min(30);
    let timeout = Duration::from_secs(timeout_secs);

    let start = Instant::now();

    // Create a new discovery client
    let discovery = MdnsDiscovery::new()?;

    // Discover servers
    let servers = discovery.discover(timeout).await?;

    // Cleanup
    if let Err(e) = discovery.shutdown() {
        tracing::warn!("Failed to shutdown mDNS discovery daemon: {}", e);
    }

    let duration_ms = start.elapsed().as_millis() as u64;
    let count = servers.len();

    // Update metrics
    state.increment_counter("mdns_discovery_requests").await;

    Ok(Json(DiscoverResponse {
        servers,
        count,
        duration_ms,
    }))
}

// ============================================================================
// Sessions
// ============================================================================

/// Create session request.
#[derive(Debug, Deserialize)]
pub struct CreateSessionRequest {
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub system_prompt: Option<String>,
    #[serde(default)]
    pub metadata: Option<serde_json::Value>,
}

/// Session response.
#[derive(Debug, Serialize)]
pub struct SessionResponse {
    pub id: String,
    pub model: String,
    pub status: String,
    pub message_count: usize,
    pub total_tokens: u64,
    pub system_prompt: Option<String>,
    pub metadata: Option<serde_json::Value>,
}

/// Create a new session.
async fn create_session(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreateSessionRequest>,
) -> AppResult<Json<SessionResponse>> {
    let session = state
        .create_session(CreateSessionOptions {
            user_id: None,
            model: req.model,
            system_prompt: req.system_prompt,
            metadata: req.metadata,
        })
        .await?;

    Ok(Json(SessionResponse {
        id: session.id,
        model: session.model,
        status: format_status(&session.status),
        message_count: session.messages.len(),
        total_tokens: session.total_tokens,
        system_prompt: session.system_prompt,
        metadata: session.metadata,
    }))
}

/// List sessions query parameters.
#[derive(Debug, Deserialize)]
pub struct ListSessionsQuery {
    #[serde(default = "default_limit")]
    pub limit: usize,
    #[serde(default)]
    pub offset: usize,
}

fn default_limit() -> usize {
    20
}

/// Session list item.
#[derive(Debug, Serialize)]
pub struct SessionListItem {
    pub id: String,
    pub model: String,
    pub status: String,
    pub message_count: usize,
    pub total_tokens: u64,
}

/// List all sessions.
async fn list_sessions(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ListSessionsQuery>,
) -> Json<Vec<SessionListItem>> {
    let sessions = state.list_sessions(query.limit, query.offset).await;
    Json(
        sessions
            .into_iter()
            .map(|s| SessionListItem {
                id: s.id,
                model: s.model,
                status: format_status(&s.status),
                message_count: s.message_count,
                total_tokens: s.total_tokens,
            })
            .collect(),
    )
}

/// Get a session by ID.
async fn get_session(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> AppResult<Json<SessionResponse>> {
    let session = state.get_session(&id).await?;
    Ok(Json(SessionResponse {
        id: session.id,
        model: session.model,
        status: format_status(&session.status),
        message_count: session.messages.len(),
        total_tokens: session.total_tokens,
        system_prompt: session.system_prompt,
        metadata: session.metadata,
    }))
}

/// Delete a session.
async fn delete_session(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> AppResult<Json<serde_json::Value>> {
    state.delete_session(&id).await?;
    Ok(Json(serde_json::json!({ "deleted": true })))
}

// ============================================================================
// Messages
// ============================================================================

/// Send message request.
#[derive(Debug, Deserialize)]
pub struct SendMessageRequest {
    pub content: String,
    #[serde(default)]
    pub role: Option<String>,
}

/// Message response.
#[derive(Debug, Serialize)]
pub struct MessageResponse {
    pub id: String,
    pub role: String,
    pub content: String,
    pub tokens: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<ToolCallResponse>>,
}

/// Tool call response.
#[derive(Debug, Serialize)]
pub struct ToolCallResponse {
    pub id: String,
    pub name: String,
    pub arguments: serde_json::Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<String>,
}

/// Send a message to a session.
async fn send_message(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(req): Json<SendMessageRequest>,
) -> AppResult<Json<MessageResponse>> {
    let message = SessionMessage {
        id: Uuid::new_v4().to_string(),
        role: req.role.unwrap_or_else(|| "user".to_string()),
        content: req.content,
        tokens: 0, // Will be calculated
        tool_calls: None,
        timestamp: std::time::Instant::now(),
    };

    let msg_clone = message.clone();
    state
        .update_session(&id, |session| {
            session.add_message(msg_clone);
        })
        .await?;

    Ok(Json(MessageResponse {
        id: message.id,
        role: message.role,
        content: message.content,
        tokens: message.tokens,
        tool_calls: None,
    }))
}

/// List messages in a session.
async fn list_messages(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> AppResult<Json<Vec<MessageResponse>>> {
    let session = state.get_session(&id).await?;
    Ok(Json(
        session
            .messages
            .into_iter()
            .map(|m| MessageResponse {
                id: m.id,
                role: m.role,
                content: m.content,
                tokens: m.tokens,
                tool_calls: m.tool_calls.map(|calls| {
                    calls
                        .into_iter()
                        .map(|c| ToolCallResponse {
                            id: c.id,
                            name: c.name,
                            arguments: serde_json::from_str(&c.arguments).unwrap_or_default(),
                            result: c.result,
                        })
                        .collect()
                }),
            })
            .collect(),
    ))
}

// ============================================================================
// Models
// ============================================================================

/// Model information.
#[derive(Debug, Serialize)]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
    pub provider: String,
    pub context_window: u32,
    pub max_output_tokens: Option<u32>,
    pub supports_vision: bool,
    pub supports_tools: bool,
    pub supports_streaming: bool,
}

/// List available models.
async fn list_models(_state: State<Arc<AppState>>) -> Json<Vec<ModelInfo>> {
    Json(vec![
        ModelInfo {
            id: "gpt-4o".to_string(),
            name: "GPT-4o".to_string(),
            provider: "openai".to_string(),
            context_window: 128000,
            max_output_tokens: Some(16384),
            supports_vision: true,
            supports_tools: true,
            supports_streaming: true,
        },
        ModelInfo {
            id: "gpt-4o-mini".to_string(),
            name: "GPT-4o Mini".to_string(),
            provider: "openai".to_string(),
            context_window: 128000,
            max_output_tokens: Some(16384),
            supports_vision: true,
            supports_tools: true,
            supports_streaming: true,
        },
        ModelInfo {
            id: "o1".to_string(),
            name: "o1".to_string(),
            provider: "openai".to_string(),
            context_window: 200000,
            max_output_tokens: Some(100000),
            supports_vision: true,
            supports_tools: false,
            supports_streaming: false,
        },
        ModelInfo {
            id: "o3-mini".to_string(),
            name: "o3-mini".to_string(),
            provider: "openai".to_string(),
            context_window: 200000,
            max_output_tokens: Some(100000),
            supports_vision: true,
            supports_tools: false,
            supports_streaming: false,
        },
        ModelInfo {
            id: "claude-3-5-sonnet-20241022".to_string(),
            name: "Claude 3.5 Sonnet".to_string(),
            provider: "anthropic".to_string(),
            context_window: 200000,
            max_output_tokens: Some(8192),
            supports_vision: true,
            supports_tools: true,
            supports_streaming: true,
        },
        ModelInfo {
            id: "claude-3-5-haiku-20241022".to_string(),
            name: "Claude 3.5 Haiku".to_string(),
            provider: "anthropic".to_string(),
            context_window: 200000,
            max_output_tokens: Some(8192),
            supports_vision: true,
            supports_tools: true,
            supports_streaming: true,
        },
    ])
}

/// Get a specific model.
async fn get_model(Path(id): Path<String>) -> AppResult<Json<ModelInfo>> {
    let models = vec![ModelInfo {
        id: "gpt-4o".to_string(),
        name: "GPT-4o".to_string(),
        provider: "openai".to_string(),
        context_window: 128000,
        max_output_tokens: Some(16384),
        supports_vision: true,
        supports_tools: true,
        supports_streaming: true,
    }];

    models
        .into_iter()
        .find(|m| m.id == id)
        .map(Json)
        .ok_or_else(|| AppError::NotFound(format!("Model not found: {id}")))
}

// ============================================================================
// Chat Completions (OpenAI-compatible)
// ============================================================================

/// Chat completion request (OpenAI-compatible).
#[derive(Debug, Deserialize)]
pub struct ChatCompletionRequest {
    pub model: String,
    pub messages: Vec<ChatMessage>,
    #[serde(default)]
    pub temperature: Option<f32>,
    #[serde(default)]
    pub max_tokens: Option<u32>,
    #[serde(default)]
    pub stream: bool,
    #[serde(default)]
    pub tools: Vec<ChatToolDefinition>,
}

/// Chat message.
#[derive(Debug, Deserialize, Serialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<serde_json::Value>>,
}

/// OpenAI-compatible tool definition for chat completions.
#[derive(Debug, Deserialize)]
pub struct ChatToolDefinition {
    pub r#type: String,
    pub function: FunctionDefinition,
}

/// Function definition.
#[derive(Debug, Deserialize)]
pub struct FunctionDefinition {
    pub name: String,
    pub description: String,
    pub parameters: serde_json::Value,
}

/// Chat completion response.
#[derive(Debug, Serialize)]
pub struct ChatCompletionResponse {
    pub id: String,
    pub object: String,
    pub created: u64,
    pub model: String,
    pub choices: Vec<ChatChoice>,
    pub usage: ChatUsage,
}

/// Chat choice.
#[derive(Debug, Serialize)]
pub struct ChatChoice {
    pub index: u32,
    pub message: ChatMessage,
    pub finish_reason: String,
}

/// Token usage.
#[derive(Debug, Serialize)]
pub struct ChatUsage {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub total_tokens: u32,
}

/// Handle chat completions by calling the actual LLM provider.
/// NOTE: This endpoint is temporarily disabled as the providers module was removed.
/// Use the TUI (cargo run --bin cortex) for LLM completions instead.
async fn chat_completions(
    State(_state): State<Arc<AppState>>,
    Json(req): Json<ChatCompletionRequest>,
) -> AppResult<Json<ChatCompletionResponse>> {
    // Return a stub response indicating the endpoint is not implemented
    // The providers module was removed as dead code - use the TUI instead
    Ok(Json(ChatCompletionResponse {
        id: format!("chatcmpl-{}", Uuid::new_v4()),
        object: "chat.completion".to_string(),
        created: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs(),
        model: req.model,
        choices: vec![ChatChoice {
            index: 0,
            message: ChatMessage {
                role: "assistant".to_string(),
                content: "Chat completions API endpoint is temporarily disabled. The providers module was removed during dead code cleanup. Please use the TUI (cargo run --bin cortex) for LLM interactions.".to_string(),
                tool_call_id: None,
                tool_calls: None,
            },
            finish_reason: "stop".to_string(),
        }],
        usage: ChatUsage {
            prompt_tokens: 0,
            completion_tokens: 0,
            total_tokens: 0,
        },
    }))
}

/// Parse model string to determine provider and model ID.
/// Supports formats like "gpt-4o", "openai/gpt-4o", "anthropic/claude-3-5-sonnet"
fn parse_model_provider(model: &str) -> (String, String) {
    if model.contains('/') {
        let parts: Vec<&str> = model.splitn(2, '/').collect();
        (parts[0].to_string(), parts[1].to_string())
    } else {
        // Infer provider from model name
        let provider =
            if model.starts_with("gpt-") || model.starts_with("o1") || model.starts_with("o3") {
                "openai"
            } else if model.starts_with("claude") {
                "anthropic"
            } else {
                "cortex" // Default to Cortex for unknown models
            };
        (provider.to_string(), model.to_string())
    }
}

// ============================================================================
// Tools
// ============================================================================

use crate::tools::{ToolDefinition, ToolExecutor, get_tool_definitions};

/// List available tools.
async fn list_tools(_state: State<Arc<AppState>>) -> Json<Vec<ToolDefinition>> {
    Json(get_tool_definitions())
}

/// Execute tool request.
#[derive(Debug, Deserialize)]
pub struct ExecuteToolRequest {
    pub arguments: serde_json::Value,
}

/// Execute tool response.
#[derive(Debug, Serialize)]
pub struct ExecuteToolResponse {
    pub success: bool,
    pub output: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<serde_json::Value>,
}

/// Execute a tool.
async fn execute_tool(
    State(_state): State<Arc<AppState>>,
    Path(name): Path<String>,
    Json(req): Json<ExecuteToolRequest>,
) -> AppResult<Json<ExecuteToolResponse>> {
    let cwd = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("/"));
    let executor = ToolExecutor::new(cwd);

    let result = executor.execute(&name, req.arguments).await;

    Ok(Json(ExecuteToolResponse {
        success: result.success,
        output: result.output,
        error: result.error,
        metadata: result.metadata,
    }))
}

// ============================================================================
// Helpers
// ============================================================================

fn format_status(status: &SessionStatus) -> String {
    match status {
        SessionStatus::Active => "active".to_string(),
        SessionStatus::Processing => "processing".to_string(),
        SessionStatus::Paused => "paused".to_string(),
        SessionStatus::Completed => "completed".to_string(),
        SessionStatus::Error(msg) => format!("error: {msg}"),
    }
}

// ============================================================================
// File Explorer
// ============================================================================

/// List files request.
#[derive(Debug, Deserialize)]
pub struct ListFilesRequest {
    #[serde(default = "default_path")]
    pub path: String,
}

fn default_path() -> String {
    "/workspace".to_string()
}

/// File entry.
#[derive(Debug, Serialize)]
pub struct FileEntry {
    pub name: String,
    pub path: String,
    #[serde(rename = "type")]
    pub file_type: String,
    pub size: u64,
    pub modified: Option<String>,
}

/// List files response.
#[derive(Debug, Serialize)]
pub struct ListFilesResponse {
    pub path: String,
    pub entries: Vec<FileEntry>,
}

/// List files in a directory.
async fn list_files(Json(req): Json<ListFilesRequest>) -> AppResult<Json<ListFilesResponse>> {
    use std::fs;

    let path = std::path::Path::new(&req.path);

    if !path.exists() {
        return Err(AppError::NotFound(format!("Path not found: {}", req.path)));
    }

    if !path.is_dir() {
        return Err(AppError::BadRequest("Path is not a directory".to_string()));
    }

    let mut entries = Vec::new();

    let dir_entries = fs::read_dir(path)
        .map_err(|e| AppError::Internal(format!("Failed to read directory: {e}")))?;

    for entry in dir_entries {
        let entry = entry.map_err(|e| AppError::Internal(format!("Failed to read entry: {e}")))?;
        let metadata = entry
            .metadata()
            .map_err(|e| AppError::Internal(format!("Failed to read metadata: {e}")))?;

        let name = entry.file_name().to_string_lossy().to_string();
        let entry_path = entry.path().to_string_lossy().to_string();

        let file_type = if metadata.is_dir() {
            "directory"
        } else if metadata.file_type().is_symlink() {
            "symlink"
        } else {
            "file"
        };

        let modified = metadata.modified().ok().map(|t| {
            let datetime: chrono::DateTime<chrono::Utc> = t.into();
            datetime.format("%Y-%m-%dT%H:%M:%S").to_string()
        });

        entries.push(FileEntry {
            name,
            path: entry_path,
            file_type: file_type.to_string(),
            size: metadata.len(),
            modified,
        });
    }

    // Sort: directories first, then alphabetically
    entries.sort_by(|a, b| match (&a.file_type[..], &b.file_type[..]) {
        ("directory", "file") | ("directory", "symlink") => std::cmp::Ordering::Less,
        ("file", "directory") | ("symlink", "directory") => std::cmp::Ordering::Greater,
        _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
    });

    Ok(Json(ListFilesResponse {
        path: req.path,
        entries,
    }))
}

/// File tree query params.
#[derive(Debug, Deserialize)]
pub struct FileTreeQuery {
    pub path: String,
    #[serde(default = "default_depth")]
    pub depth: usize,
}

fn default_depth() -> usize {
    3
}

/// Maximum depth limit for file tree to prevent stack overflow and DoS.
const MAX_TREE_DEPTH: usize = 20;

/// Maximum number of entries per directory to prevent memory exhaustion.
const MAX_ENTRIES_PER_DIR: usize = 1000;

/// File tree node.
#[derive(Debug, Serialize)]
pub struct FileTreeNode {
    pub name: String,
    pub path: String,
    #[serde(rename = "isDir")]
    pub is_dir: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub children: Option<Vec<FileTreeNode>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub truncated: Option<bool>,
}

/// Get file tree with depth limiting and safeguards.
async fn get_file_tree(Query(query): Query<FileTreeQuery>) -> AppResult<Json<FileTreeNode>> {
    use std::fs;

    // Enforce maximum depth limit to prevent stack overflow
    let max_depth = query.depth.min(MAX_TREE_DEPTH);

    /// Build file tree iteratively to avoid stack overflow on deep structures.
    fn build_tree(path: &std::path::Path, depth: usize, max_depth: usize) -> Option<FileTreeNode> {
        // Hard safety check
        if depth > MAX_TREE_DEPTH {
            return None;
        }

        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| path.to_string_lossy().to_string());

        let is_dir = path.is_dir();
        let mut truncated = None;

        let children = if is_dir && depth < max_depth {
            match fs::read_dir(path) {
                Ok(entries) => {
                    let filtered_entries: Vec<_> = entries
                        .filter_map(|e| e.ok())
                        .filter(|entry| {
                            let entry_name = entry.file_name().to_string_lossy().to_string();
                            // Skip hidden files and common ignored directories
                            !entry_name.starts_with('.')
                                && !matches!(
                                    entry_name.as_str(),
                                    "node_modules"
                                        | "target"
                                        | "dist"
                                        | "build"
                                        | "__pycache__"
                                        | ".git"
                                        | "venv"
                                        | ".venv"
                                )
                        })
                        .take(MAX_ENTRIES_PER_DIR + 1) // Take one extra to detect truncation
                        .collect();

                    // Check if we hit the limit
                    let was_truncated = filtered_entries.len() > MAX_ENTRIES_PER_DIR;
                    if was_truncated {
                        truncated = Some(true);
                    }

                    let mut children: Vec<FileTreeNode> = filtered_entries
                        .into_iter()
                        .take(MAX_ENTRIES_PER_DIR)
                        .filter_map(|entry| {
                            let entry_path = entry.path();
                            build_tree(&entry_path, depth + 1, max_depth)
                        })
                        .collect();

                    // Sort: folders first, then files, alphabetically
                    children.sort_by(|a, b| match (a.is_dir, b.is_dir) {
                        (true, false) => std::cmp::Ordering::Less,
                        (false, true) => std::cmp::Ordering::Greater,
                        _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                    });

                    Some(children)
                }
                Err(_) => None,
            }
        } else if is_dir {
            // Directory but max depth reached - indicate it has potential children
            Some(vec![])
        } else {
            None
        };

        Some(FileTreeNode {
            name,
            path: path.to_string_lossy().to_string(),
            is_dir,
            children,
            truncated,
        })
    }

    let path = std::path::Path::new(&query.path);

    if !path.exists() {
        return Err(AppError::NotFound(format!(
            "Path not found: {}",
            query.path
        )));
    }

    let tree = build_tree(path, 0, max_depth)
        .ok_or_else(|| AppError::Internal("Failed to build file tree".to_string()))?;

    Ok(Json(tree))
}

/// Read file request.
#[derive(Debug, Deserialize)]
pub struct ReadFileRequest {
    pub path: String,
}

/// Read file response.
#[derive(Debug, Serialize)]
pub struct ReadFileResponse {
    pub path: String,
    pub content: String,
    pub size: u64,
}

/// Read file content.
async fn read_file(Json(req): Json<ReadFileRequest>) -> AppResult<Json<ReadFileResponse>> {
    use std::fs;

    let path = std::path::Path::new(&req.path);

    if !path.exists() {
        return Err(AppError::NotFound(format!("File not found: {}", req.path)));
    }

    if !path.is_file() {
        return Err(AppError::BadRequest("Path is not a file".to_string()));
    }

    let content = fs::read_to_string(path)
        .map_err(|e| AppError::Internal(format!("Failed to read file: {e}")))?;

    let size = path.metadata().map(|m| m.len()).unwrap_or(0);

    Ok(Json(ReadFileResponse {
        path: req.path,
        content,
        size,
    }))
}

/// Write file request.
#[derive(Debug, Deserialize)]
pub struct WriteFileRequest {
    pub path: String,
    pub content: String,
}

/// Write file response.
#[derive(Debug, Serialize)]
pub struct WriteFileResponse {
    pub path: String,
    pub size: u64,
    pub success: bool,
}

/// Write file content.
async fn write_file(Json(req): Json<WriteFileRequest>) -> AppResult<Json<WriteFileResponse>> {
    use std::fs;

    let path = std::path::Path::new(&req.path);

    // Validate path to prevent traversal attacks
    let validated_path = validate_path_for_write(path).map_err(|e| AppError::BadRequest(e))?;

    // Create parent directories if needed
    if let Some(parent) = validated_path.parent()
        && !parent.exists()
    {
        fs::create_dir_all(parent)
            .map_err(|e| AppError::Internal(format!("Failed to create directory: {e}")))?;
    }

    fs::write(&validated_path, &req.content)
        .map_err(|e| AppError::Internal(format!("Failed to write file: {e}")))?;

    Ok(Json(WriteFileResponse {
        path: req.path.clone(),
        size: req.content.len() as u64,
        success: true,
    }))
}

/// Delete file request.
#[derive(Debug, Deserialize)]
pub struct DeleteFileRequest {
    pub path: String,
}

/// Delete file response.
#[derive(Debug, Serialize)]
pub struct DeleteFileResponse {
    pub path: String,
    pub success: bool,
}

/// Delete file or directory.
async fn delete_file(Json(req): Json<DeleteFileRequest>) -> AppResult<Json<DeleteFileResponse>> {
    use std::fs;

    let path = std::path::Path::new(&req.path);

    // Validate path to prevent traversal attacks
    let validated_path = validate_path_for_delete(path).map_err(|e| AppError::BadRequest(e))?;

    if !validated_path.exists() {
        return Err(AppError::NotFound(format!("Path not found: {}", req.path)));
    }

    if validated_path.is_dir() {
        fs::remove_dir_all(&validated_path)
            .map_err(|e| AppError::Internal(format!("Failed to delete directory: {e}")))?;
    } else {
        fs::remove_file(&validated_path)
            .map_err(|e| AppError::Internal(format!("Failed to delete file: {e}")))?;
    }

    Ok(Json(DeleteFileResponse {
        path: req.path,
        success: true,
    }))
}

/// Create directory request.
#[derive(Debug, Deserialize)]
pub struct CreateDirRequest {
    pub path: String,
}

/// Create directory.
async fn create_directory(
    Json(req): Json<CreateDirRequest>,
) -> AppResult<Json<DeleteFileResponse>> {
    use std::fs;

    let path = std::path::Path::new(&req.path);

    fs::create_dir_all(path)
        .map_err(|e| AppError::Internal(format!("Failed to create directory: {e}")))?;

    Ok(Json(DeleteFileResponse {
        path: req.path,
        success: true,
    }))
}

/// Rename request.
#[derive(Debug, Deserialize)]
pub struct RenameRequest {
    pub old_path: String,
    pub new_path: String,
}

/// Rename file or directory.
async fn rename_file(Json(req): Json<RenameRequest>) -> AppResult<Json<DeleteFileResponse>> {
    use std::fs;

    let old_path = std::path::Path::new(&req.old_path);

    if !old_path.exists() {
        return Err(AppError::NotFound(format!(
            "Path not found: {}",
            req.old_path
        )));
    }

    fs::rename(&req.old_path, &req.new_path)
        .map_err(|e| AppError::Internal(format!("Failed to rename: {e}")))?;

    Ok(Json(DeleteFileResponse {
        path: req.new_path,
        success: true,
    }))
}

/// Watch for file changes via Server-Sent Events.
async fn watch_files(
    State(state): State<Arc<AppState>>,
) -> axum::response::Sse<
    impl futures::Stream<Item = Result<axum::response::sse::Event, std::convert::Infallible>>,
> {
    use axum::response::sse::{Event, KeepAlive};

    let mut rx = state.subscribe_file_changes();

    let stream = async_stream::stream! {
        // Send initial connected event
        yield Ok(Event::default().event("connected").data("File watcher connected"));

        loop {
            match rx.recv().await {
                Ok(event) => {
                    if let Ok(json) = serde_json::to_string(&event) {
                        yield Ok(Event::default().event("file_change").data(json));
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                    // Skip lagged events
                    continue;
                }
                Err(tokio::sync::broadcast::error::RecvError::Closed) => {
                    break;
                }
            }
        }
    };

    axum::response::Sse::new(stream).keep_alive(KeepAlive::default())
}

// ============================================================================
// Port Proxy (for dev servers inside container)
// ============================================================================

/// List open ports on localhost.
async fn list_open_ports() -> Json<Vec<u16>> {
    let ports_to_check: Vec<u16> = vec![
        3000, 3001, 3002, 3003, // React, Next.js
        4000, 4173, 4200, // Angular, Vite preview
        5000, 5173, 5174, // Vite, Flask
        8000, 8080, 8081, // Django, generic
    ];

    let mut open_ports = Vec::new();

    for port in ports_to_check {
        if std::net::TcpStream::connect(format!("127.0.0.1:{port}")).is_ok() {
            open_ports.push(port);
        }
    }

    Json(open_ports)
}

/// Proxy request to a local port (root path).
async fn proxy_to_port(Path(port): Path<u16>) -> AppResult<axum::response::Response> {
    proxy_to_port_path(Path((port, String::new()))).await
}

/// Proxy request to a local port with path.
async fn proxy_to_port_path(
    Path((port, path)): Path<(u16, String)>,
) -> AppResult<axum::response::Response> {
    use axum::body::Body;
    use axum::http::{StatusCode, header};

    let target_url = format!("http://127.0.0.1:{port}/{path}");

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|e| AppError::Internal(format!("Failed to create HTTP client: {e}")))?;

    let response = client
        .get(&target_url)
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("Proxy request failed: {e}")))?;

    let status = response.status();
    let headers = response.headers().clone();
    let body = response
        .bytes()
        .await
        .map_err(|e| AppError::Internal(format!("Failed to read response: {e}")))?;

    let mut builder = axum::response::Response::builder()
        .status(StatusCode::from_u16(status.as_u16()).unwrap_or(StatusCode::OK));

    // Forward content-type
    if let Some(ct) = headers.get(reqwest::header::CONTENT_TYPE)
        && let Ok(v) = ct.to_str()
    {
        builder = builder.header(header::CONTENT_TYPE, v);
    }

    // Add CORS headers
    builder = builder
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .header(
            header::ACCESS_CONTROL_ALLOW_METHODS,
            "GET, POST, PUT, DELETE, OPTIONS",
        )
        .header(header::ACCESS_CONTROL_ALLOW_HEADERS, "*");

    builder
        .body(Body::from(body))
        .map_err(|e| AppError::Internal(format!("Failed to build response: {e}")))
}

// ============================================================================
// Custom Agents API
// ============================================================================

/// Agent definition.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentDefinition {
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub tools: Vec<String>,
    #[serde(default = "default_model")]
    pub model: String,
    #[serde(default = "default_permission_mode")]
    pub permission_mode: String,
    pub prompt: String,
    #[serde(default)]
    pub scope: String,
}

fn default_model() -> String {
    "inherit".to_string()
}
fn default_permission_mode() -> String {
    "default".to_string()
}

/// Create agent request.
#[derive(Debug, Deserialize)]
pub struct CreateAgentRequest {
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub tools: Vec<String>,
    #[serde(default = "default_model")]
    pub model: String,
    #[serde(default = "default_permission_mode")]
    pub permission_mode: String,
    pub prompt: String,
    #[serde(default)]
    pub scope: String,
}

/// List all agents.
async fn list_agents() -> AppResult<Json<Vec<AgentDefinition>>> {
    let mut agents = Vec::new();

    // Project agents (.factory/agents/)
    let project_dir = std::path::Path::new(".factory/agents");
    if project_dir.exists() {
        if let Ok(entries) = std::fs::read_dir(project_dir) {
            for entry in entries.flatten() {
                if let Some(agent) = read_agent_file(&entry.path(), "project") {
                    agents.push(agent);
                }
            }
        }
    }

    // User agents (~/.factory/agents/)
    if let Some(home) = dirs::home_dir() {
        let user_dir = home.join(".factory/agents");
        if user_dir.exists() {
            if let Ok(entries) = std::fs::read_dir(&user_dir) {
                for entry in entries.flatten() {
                    if let Some(agent) = read_agent_file(&entry.path(), "user") {
                        agents.push(agent);
                    }
                }
            }
        }
    }

    Ok(Json(agents))
}

fn read_agent_file(path: &std::path::Path, scope: &str) -> Option<AgentDefinition> {
    if path.extension().and_then(|e| e.to_str()) != Some("md") {
        return None;
    }

    let content = std::fs::read_to_string(path).ok()?;
    let name = path.file_stem()?.to_str()?.to_string();

    // Parse YAML frontmatter
    if content.starts_with("---") {
        let parts: Vec<&str> = content.splitn(3, "---").collect();
        if parts.len() >= 3 {
            if let Ok(frontmatter) = serde_yaml::from_str::<serde_json::Value>(parts[1]) {
                return Some(AgentDefinition {
                    name,
                    description: frontmatter["description"]
                        .as_str()
                        .unwrap_or("")
                        .to_string(),
                    tools: frontmatter["tools"]
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .filter_map(|v| v.as_str().map(String::from))
                                .collect()
                        })
                        .unwrap_or_default(),
                    model: frontmatter["model"]
                        .as_str()
                        .unwrap_or("inherit")
                        .to_string(),
                    permission_mode: frontmatter["permissionMode"]
                        .as_str()
                        .unwrap_or("default")
                        .to_string(),
                    prompt: parts[2].trim().to_string(),
                    scope: scope.to_string(),
                });
            }
        }
    }

    // No frontmatter - entire file is the prompt
    Some(AgentDefinition {
        name,
        description: String::new(),
        tools: Vec::new(),
        model: "inherit".to_string(),
        permission_mode: "default".to_string(),
        prompt: content,
        scope: scope.to_string(),
    })
}

/// Get a specific agent.
async fn get_agent(Path(name): Path<String>) -> AppResult<Json<AgentDefinition>> {
    // Check project first
    let project_path = std::path::Path::new(".factory/agents").join(format!("{}.md", name));
    if let Some(agent) = read_agent_file(&project_path, "project") {
        return Ok(Json(agent));
    }

    // Check user
    if let Some(home) = dirs::home_dir() {
        let user_path = home.join(".factory/agents").join(format!("{}.md", name));
        if let Some(agent) = read_agent_file(&user_path, "user") {
            return Ok(Json(agent));
        }
    }

    Err(AppError::NotFound(format!("Agent not found: {}", name)))
}

/// Create or update an agent.
async fn create_agent(Json(req): Json<CreateAgentRequest>) -> AppResult<Json<AgentDefinition>> {
    let dir = if req.scope == "project" {
        std::path::PathBuf::from(".factory/agents")
    } else {
        dirs::home_dir()
            .ok_or_else(|| AppError::Internal("Cannot find home directory".to_string()))?
            .join(".factory/agents")
    };

    std::fs::create_dir_all(&dir)
        .map_err(|e| AppError::Internal(format!("Failed to create directory: {}", e)))?;

    let path = dir.join(format!("{}.md", req.name));

    // Build markdown with YAML frontmatter
    let content = format!(
        "---\ndescription: {}\ntools: [{}]\nmodel: {}\npermissionMode: {}\n---\n\n{}",
        serde_yaml::to_string(&req.description)
            .unwrap_or_default()
            .trim(),
        req.tools
            .iter()
            .map(|t| format!("\"{}\"", t))
            .collect::<Vec<_>>()
            .join(", "),
        req.model,
        req.permission_mode,
        req.prompt
    );

    std::fs::write(&path, &content)
        .map_err(|e| AppError::Internal(format!("Failed to write agent file: {}", e)))?;

    Ok(Json(AgentDefinition {
        name: req.name,
        description: req.description,
        tools: req.tools,
        model: req.model,
        permission_mode: req.permission_mode,
        prompt: req.prompt,
        scope: req.scope,
    }))
}

/// Delete an agent.
async fn delete_agent(Path(name): Path<String>) -> AppResult<Json<serde_json::Value>> {
    // Try project first
    let project_path = std::path::Path::new(".factory/agents").join(format!("{}.md", name));
    if project_path.exists() {
        std::fs::remove_file(&project_path)
            .map_err(|e| AppError::Internal(format!("Failed to delete: {}", e)))?;
        return Ok(Json(serde_json::json!({"deleted": true})));
    }

    // Try user
    if let Some(home) = dirs::home_dir() {
        let user_path = home.join(".factory/agents").join(format!("{}.md", name));
        if user_path.exists() {
            std::fs::remove_file(&user_path)
                .map_err(|e| AppError::Internal(format!("Failed to delete: {}", e)))?;
            return Ok(Json(serde_json::json!({"deleted": true})));
        }
    }

    Err(AppError::NotFound(format!("Agent not found: {}", name)))
}

/// List built-in agents.
async fn list_builtin_agents() -> Json<Vec<AgentDefinition>> {
    Json(vec![
        AgentDefinition {
            name: "general".to_string(),
            description: "General purpose agent for coding and file operations".to_string(),
            tools: vec!["*".to_string()],
            model: "inherit".to_string(),
            permission_mode: "default".to_string(),
            prompt: String::new(),
            scope: "builtin".to_string(),
        },
        AgentDefinition {
            name: "explore".to_string(),
            description: "Fast exploration agent for reading and searching code".to_string(),
            tools: vec!["Read".to_string(), "Grep".to_string(), "Glob".to_string(), "LS".to_string()],
            model: "inherit".to_string(),
            permission_mode: "default".to_string(),
            prompt: "You are a code exploration assistant. Focus on reading and understanding code without making changes.".to_string(),
            scope: "builtin".to_string(),
        },
        AgentDefinition {
            name: "research".to_string(),
            description: "Research and analysis agent for web searches and documentation".to_string(),
            tools: vec!["Read".to_string(), "WebSearch".to_string(), "FetchUrl".to_string()],
            model: "inherit".to_string(),
            permission_mode: "default".to_string(),
            prompt: "You are a research assistant. Help users find information, documentation, and answers to their questions.".to_string(),
            scope: "builtin".to_string(),
        },
    ])
}

/// Update agent request.
#[derive(Debug, Deserialize)]
pub struct UpdateAgentRequest {
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub tools: Option<Vec<String>>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub permission_mode: Option<String>,
    #[serde(default)]
    pub prompt: Option<String>,
}

/// Update an existing agent.
async fn update_agent(
    Path(name): Path<String>,
    Json(req): Json<UpdateAgentRequest>,
) -> AppResult<Json<AgentDefinition>> {
    // Find existing agent
    let project_path = std::path::Path::new(".factory/agents").join(format!("{}.md", name));
    let user_path =
        dirs::home_dir().map(|h| h.join(".factory/agents").join(format!("{}.md", name)));

    let (existing, path) = if let Some(agent) = read_agent_file(&project_path, "project") {
        (agent, project_path)
    } else if let Some(ref user_path) = user_path {
        if let Some(agent) = read_agent_file(user_path, "user") {
            (agent, user_path.clone())
        } else {
            return Err(AppError::NotFound(format!("Agent not found: {}", name)));
        }
    } else {
        return Err(AppError::NotFound(format!("Agent not found: {}", name)));
    };

    // Merge updates
    let updated = AgentDefinition {
        name: existing.name,
        description: req.description.unwrap_or(existing.description),
        tools: req.tools.unwrap_or(existing.tools),
        model: req.model.unwrap_or(existing.model),
        permission_mode: req.permission_mode.unwrap_or(existing.permission_mode),
        prompt: req.prompt.unwrap_or(existing.prompt),
        scope: existing.scope,
    };

    // Write back
    let content = format!(
        "---\ndescription: {}\ntools: [{}]\nmodel: {}\npermissionMode: {}\n---\n\n{}",
        serde_yaml::to_string(&updated.description)
            .unwrap_or_default()
            .trim(),
        updated
            .tools
            .iter()
            .map(|t| format!("\"{}\"", t))
            .collect::<Vec<_>>()
            .join(", "),
        updated.model,
        updated.permission_mode,
        updated.prompt
    );

    std::fs::write(&path, &content)
        .map_err(|e| AppError::Internal(format!("Failed to update agent: {}", e)))?;

    Ok(Json(updated))
}

/// Import agent request.
#[derive(Debug, Deserialize)]
pub struct ImportAgentRequest {
    /// Content of the agent file (markdown).
    pub content: String,
    /// Format of the content.
    #[serde(default = "default_format")]
    pub format: String,
    /// Where to save (project or user).
    #[serde(default = "default_scope")]
    pub scope: String,
}

fn default_format() -> String {
    "auto".to_string()
}

fn default_scope() -> String {
    "user".to_string()
}

/// Import an agent from file content.
async fn import_agent(Json(req): Json<ImportAgentRequest>) -> AppResult<Json<AgentDefinition>> {
    // Parse the content to extract name and other metadata
    let (name, agent) = parse_agent_content(&req.content, &req.format)?;

    // Determine directory
    let dir = if req.scope == "project" {
        std::path::PathBuf::from(".factory/agents")
    } else {
        dirs::home_dir()
            .ok_or_else(|| AppError::Internal("Cannot find home directory".to_string()))?
            .join(".factory/agents")
    };

    std::fs::create_dir_all(&dir)
        .map_err(|e| AppError::Internal(format!("Failed to create directory: {}", e)))?;

    let path = dir.join(format!("{}.md", name));

    // Write the file
    std::fs::write(&path, &req.content)
        .map_err(|e| AppError::Internal(format!("Failed to write agent file: {}", e)))?;

    Ok(Json(AgentDefinition {
        name,
        description: agent.description,
        tools: agent.tools,
        model: agent.model,
        permission_mode: agent.permission_mode,
        prompt: agent.prompt,
        scope: req.scope,
    }))
}

/// Parse agent content from various formats.
fn parse_agent_content(content: &str, format: &str) -> AppResult<(String, AgentDefinition)> {
    // Try to extract name from YAML frontmatter
    let (name, description, tools, model, permission_mode, prompt) = if content.starts_with("---") {
        let parts: Vec<&str> = content.splitn(3, "---").collect();
        if parts.len() >= 3 {
            if let Ok(frontmatter) = serde_yaml::from_str::<serde_json::Value>(parts[1]) {
                let name = frontmatter["name"]
                    .as_str()
                    .unwrap_or("imported-agent")
                    .to_string();
                let description = frontmatter["description"]
                    .as_str()
                    .unwrap_or("")
                    .to_string();
                let tools = frontmatter["tools"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|v| v.as_str().map(String::from))
                            .collect()
                    })
                    .unwrap_or_default();
                let model = frontmatter["model"]
                    .as_str()
                    .unwrap_or("inherit")
                    .to_string();
                let permission_mode = frontmatter["permissionMode"]
                    .as_str()
                    .unwrap_or("default")
                    .to_string();
                let prompt = parts[2].trim().to_string();

                (name, description, tools, model, permission_mode, prompt)
            } else {
                return Err(AppError::BadRequest("Invalid YAML frontmatter".to_string()));
            }
        } else {
            return Err(AppError::BadRequest("Invalid markdown format".to_string()));
        }
    } else {
        // No frontmatter - generate a name and use content as prompt
        let name = "imported-agent".to_string();
        (
            name,
            String::new(),
            Vec::new(),
            "inherit".to_string(),
            "default".to_string(),
            content.to_string(),
        )
    };

    Ok((
        name.clone(),
        AgentDefinition {
            name,
            description,
            tools,
            model,
            permission_mode,
            prompt,
            scope: String::new(),
        },
    ))
}

/// Generate prompt request.
#[derive(Debug, Deserialize)]
pub struct GeneratePromptRequest {
    pub description: String,
    #[serde(default)]
    pub tools: Vec<String>,
    pub name: Option<String>,
}

/// Generate prompt response.
#[derive(Debug, Serialize)]
pub struct GeneratePromptResponse {
    pub name: String,
    pub description: String,
    pub prompt: String,
    pub tools: Vec<String>,
    pub model: String,
    pub permission_mode: String,
}

/// Generate an agent prompt using AI via cortex-core.
/// NOTE: This endpoint is temporarily disabled as the providers module was removed.
async fn generate_agent_prompt(
    State(_state): State<Arc<AppState>>,
    Json(req): Json<GeneratePromptRequest>,
) -> AppResult<Json<GeneratePromptResponse>> {
    // Return a stub response - providers module was removed
    let name = req.name.unwrap_or_else(|| "custom-agent".to_string());
    Ok(Json(GeneratePromptResponse {
        name: name.clone(),
        description: format!("Agent for: {}", req.description),
        prompt: format!(
            "You are an AI assistant specialized in: {}\n\nPlease help the user with tasks related to this domain.",
            req.description
        ),
        tools: if req.tools.is_empty() {
            vec![
                "Read".to_string(),
                "Create".to_string(),
                "Edit".to_string(),
                "Execute".to_string(),
            ]
        } else {
            req.tools
        },
        model: "inherit".to_string(),
        permission_mode: "default".to_string(),
    }))

    // NOTE: The code below is commented out because the providers module was removed.
    // To re-enable AI-powered prompt generation, use the client module instead.
    /*
    use cortex_engine::client::types::Message;

    let _meta_prompt = format!(
        r#"You are an expert at creating AI agent system prompts. Based on the user's description, generate a complete agent configuration.

User's description: "{}"
{}
{}

Generate a JSON response with the following structure:
{{
  "name": "agent-name-in-kebab-case",
  "description": "A concise one-line description of when to use this agent",
  "prompt": "The full system prompt for this agent. Be detailed and specific about:\n- The agent's role and expertise\n- Step-by-step instructions for how to approach tasks\n- Best practices and guidelines to follow\n- Output format expectations\n- Any constraints or limitations",
  "tools": ["list", "of", "recommended", "tools"],
  "model": "inherit",
  "permission_mode": "default"
}}

Available tools: Read, Create, Edit, Glob, Grep, Execute, LS, WebSearch, FetchUrl, TodoWrite

For permission_mode, choose from:
- "default": Normal permission prompts
- "acceptEdits": Auto-accept file edits
- "bypassPermissions": Skip all prompts (dangerous)
- "plan": Read-only planning mode

For model, use "inherit" unless the task specifically needs a different model capability.

IMPORTANT: Return ONLY valid JSON, no markdown code blocks or additional text."#,
        req.description,
        if !req.tools.is_empty() {
            format!("Suggested tools: {}", req.tools.join(", "))
        } else {
            String::new()
        },
        if let Some(name) = &req.name {
            format!("Suggested name: {}", name)
        } else {
            String::new()
        }
    );
    */
}

// ============================================================================
// Stored Sessions (Persistent)
// ============================================================================

use crate::storage::{StoredMessage, StoredSession};

/// List all stored sessions.
async fn list_stored_sessions(
    State(state): State<Arc<AppState>>,
) -> AppResult<Json<Vec<StoredSession>>> {
    let sessions = state
        .cli_sessions
        .storage()
        .list_sessions()
        .map_err(|e| AppError::Internal(format!("Failed to list sessions: {}", e)))?;
    Ok(Json(sessions))
}

/// Get a stored session by ID.
async fn get_stored_session(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> AppResult<Json<StoredSession>> {
    let session = state
        .cli_sessions
        .storage()
        .load_session(&id)
        .map_err(|e| AppError::NotFound(format!("Session not found: {}", e)))?;
    Ok(Json(session))
}

/// Delete a stored session.
async fn delete_stored_session(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> AppResult<Json<serde_json::Value>> {
    state
        .cli_sessions
        .storage()
        .delete_session(&id)
        .map_err(|e| AppError::Internal(format!("Failed to delete session: {}", e)))?;
    Ok(Json(serde_json::json!({"deleted": true})))
}

/// Get session history (all messages).
async fn get_session_history(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> AppResult<Json<Vec<StoredMessage>>> {
    let messages = state
        .cli_sessions
        .storage()
        .read_history(&id)
        .map_err(|e| AppError::Internal(format!("Failed to read history: {}", e)))?;
    Ok(Json(messages))
}

// ============================================================================
// Terminals (Functionality removed - stubs for API compatibility)
// ============================================================================

/// Terminal info response.
#[derive(Debug, Serialize)]
pub struct TerminalResponse {
    pub id: String,
    pub name: String,
    pub cwd: String,
    pub status: String,
    pub created_at: u64,
    pub exit_code: Option<i32>,
}

/// Terminal log entry.
#[derive(Debug, Serialize)]
pub struct TerminalLogEntry {
    pub timestamp: u64,
    pub content: String,
    pub stream: String,
}

/// List all terminals.
/// NOTE: Terminal functionality has been removed. Returns empty list.
async fn list_terminals(
    State(_state): State<Arc<AppState>>,
) -> AppResult<Json<Vec<TerminalResponse>>> {
    // Terminal functionality removed - return empty list
    Ok(Json(Vec::new()))
}

/// Query params for terminal logs.
#[derive(Debug, Deserialize)]
pub struct TerminalLogsQuery {
    #[serde(default = "default_tail")]
    pub tail: usize,
}

fn default_tail() -> usize {
    1000
}

/// Get terminal logs.
/// NOTE: Terminal functionality has been removed. Always returns not found.
async fn get_terminal_logs(
    State(_state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(_query): Query<TerminalLogsQuery>,
) -> AppResult<Json<Vec<TerminalLogEntry>>> {
    // Terminal functionality removed
    Err(AppError::NotFound(format!(
        "Terminal not found: {}. Terminal functionality has been removed.",
        id
    )))
}

// ============================================================================
// Search
// ============================================================================

#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    pub path: String,
    pub query: String,
    #[serde(default)]
    pub case_sensitive: bool,
    #[serde(default)]
    pub regex: bool,
    #[serde(default)]
    pub whole_word: bool,
    pub include: Option<String>,
    pub exclude: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct SearchMatch {
    pub line: usize,
    pub column: usize,
    pub text: String,
    pub match_start: usize,
    pub match_end: usize,
}

#[derive(Debug, Serialize)]
pub struct SearchResult {
    pub file: String,
    pub matches: Vec<SearchMatch>,
}

#[derive(Debug, Serialize)]
pub struct SearchResponse {
    pub results: Vec<SearchResult>,
}

async fn search_project(Query(query): Query<SearchQuery>) -> AppResult<Json<SearchResponse>> {
    use std::path::Path;
    use std::process::Command;

    let path = Path::new(&query.path);
    if !path.exists() {
        return Ok(Json(SearchResponse { results: vec![] }));
    }

    // Use ripgrep for fast searching
    let mut cmd = Command::new("rg");
    cmd.arg("--json").arg("--line-number").arg("--column");

    if !query.case_sensitive {
        cmd.arg("-i");
    }
    if query.whole_word {
        cmd.arg("-w");
    }
    if !query.regex {
        cmd.arg("-F");
    }

    if let Some(include) = &query.include {
        for pattern in include.split(',') {
            cmd.arg("-g").arg(pattern.trim());
        }
    }

    if let Some(exclude) = &query.exclude {
        for pattern in exclude.split(',') {
            cmd.arg("-g").arg(format!("!{}", pattern.trim()));
        }
    }

    // Default excludes
    cmd.arg("-g")
        .arg("!node_modules")
        .arg("-g")
        .arg("!.git")
        .arg("-g")
        .arg("!target")
        .arg("-g")
        .arg("!dist")
        .arg("-g")
        .arg("!build");

    cmd.arg(&query.query).arg(&query.path);

    let output = cmd.output();

    match output {
        Ok(output) => {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let mut results: std::collections::HashMap<String, Vec<SearchMatch>> =
                std::collections::HashMap::new();

            for line in stdout.lines() {
                if let Ok(json) = serde_json::from_str::<serde_json::Value>(line) {
                    if json["type"] == "match" {
                        if let (Some(path), Some(line_num), Some(text)) = (
                            json["data"]["path"]["text"].as_str(),
                            json["data"]["line_number"].as_u64(),
                            json["data"]["lines"]["text"].as_str(),
                        ) {
                            let rel_path = path
                                .strip_prefix(&format!("{}/", query.path))
                                .unwrap_or(path)
                                .to_string();

                            let column = json["data"]["submatches"][0]["start"]
                                .as_u64()
                                .unwrap_or(0) as usize;
                            let match_end =
                                json["data"]["submatches"][0]["end"].as_u64().unwrap_or(0) as usize;

                            let entry = results.entry(rel_path.clone()).or_insert_with(Vec::new);
                            entry.push(SearchMatch {
                                line: line_num as usize,
                                column,
                                text: text.trim_end().to_string(),
                                match_start: column,
                                match_end,
                            });
                        }
                    }
                }
            }

            let results: Vec<SearchResult> = results
                .into_iter()
                .map(|(file, matches)| SearchResult { file, matches })
                .collect();

            Ok(Json(SearchResponse { results }))
        }
        Err(_) => {
            // Fallback: ripgrep not available
            Ok(Json(SearchResponse { results: vec![] }))
        }
    }
}

// ============================================================================
// Git
// ============================================================================

#[derive(Debug, Deserialize)]
pub struct GitPathQuery {
    pub path: String,
}

#[derive(Debug, Serialize)]
pub struct GitStatusFile {
    pub path: String,
    pub status: String,
    pub staged: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conflict_type: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct GitStatusResponse {
    pub branch: Option<String>,
    pub staged: Vec<GitStatusFile>,
    pub unstaged: Vec<GitStatusFile>,
    pub conflicts: Vec<GitStatusFile>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ahead: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub behind: Option<u32>,
}

async fn git_status(Query(query): Query<GitPathQuery>) -> AppResult<Json<GitStatusResponse>> {
    use std::process::Command;

    let output = Command::new("git")
        .args(&["-C", &query.path, "status", "--porcelain=v2", "-b"])
        .output();

    match output {
        Ok(output) => {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let mut branch = None;
            let mut ahead: Option<u32> = None;
            let mut behind: Option<u32> = None;
            let mut staged = vec![];
            let mut unstaged = vec![];
            let mut conflicts = vec![];

            for line in stdout.lines() {
                if line.starts_with("# branch.head ") {
                    branch = Some(line[14..].to_string());
                } else if line.starts_with("# branch.ab ") {
                    // Parse ahead/behind: # branch.ab +1 -2
                    let parts: Vec<&str> = line[12..].split_whitespace().collect();
                    if parts.len() >= 2 {
                        ahead = parts[0].trim_start_matches('+').parse().ok();
                        behind = parts[1].trim_start_matches('-').parse().ok();
                    }
                } else if line.starts_with("1 ") || line.starts_with("2 ") {
                    // Changed entries: 1 XY sub mH mI mW hH hI path
                    let parts: Vec<&str> = line.splitn(9, ' ').collect();
                    if parts.len() >= 9 {
                        let xy = parts[1];
                        let path = parts[8].to_string();
                        let index_status = &xy[0..1];
                        let worktree_status = &xy[1..2];

                        if index_status != "." {
                            staged.push(GitStatusFile {
                                path: path.clone(),
                                status: status_char_to_string(index_status),
                                staged: true,
                                conflict_type: None,
                            });
                        }

                        if worktree_status != "." {
                            unstaged.push(GitStatusFile {
                                path,
                                status: status_char_to_string(worktree_status),
                                staged: false,
                                conflict_type: None,
                            });
                        }
                    }
                } else if line.starts_with("? ") {
                    // Untracked: ? path
                    let path = line[2..].to_string();
                    unstaged.push(GitStatusFile {
                        path,
                        status: "untracked".to_string(),
                        staged: false,
                        conflict_type: None,
                    });
                } else if line.starts_with("u ") {
                    // Unmerged (conflict): u XY sub m1 m2 m3 mW h1 h2 h3 path
                    let parts: Vec<&str> = line.splitn(11, ' ').collect();
                    if parts.len() >= 11 {
                        let xy = parts[1];
                        let path = parts[10].to_string();
                        let conflict_type = match xy {
                            "DD" => Some("both-deleted".to_string()),
                            "AU" => Some("added-by-us".to_string()),
                            "UD" => Some("deleted-by-them".to_string()),
                            "UA" => Some("added-by-them".to_string()),
                            "DU" => Some("deleted-by-us".to_string()),
                            "AA" => Some("both-added".to_string()),
                            "UU" => Some("both-modified".to_string()),
                            _ => Some("conflict".to_string()),
                        };
                        conflicts.push(GitStatusFile {
                            path,
                            status: "conflict".to_string(),
                            staged: false,
                            conflict_type,
                        });
                    }
                }
            }

            Ok(Json(GitStatusResponse {
                branch,
                staged,
                unstaged,
                conflicts,
                ahead,
                behind,
            }))
        }
        Err(_) => Ok(Json(GitStatusResponse {
            branch: None,
            staged: vec![],
            unstaged: vec![],
            conflicts: vec![],
            ahead: None,
            behind: None,
        })),
    }
}

fn status_char_to_string(c: &str) -> String {
    match c {
        "M" => "modified",
        "A" => "added",
        "D" => "deleted",
        "R" => "renamed",
        "C" => "copied",
        "U" => "unmerged",
        "?" => "untracked",
        _ => "unknown",
    }
    .to_string()
}

async fn git_branch(Query(query): Query<GitPathQuery>) -> AppResult<Json<serde_json::Value>> {
    use std::process::Command;

    let output = Command::new("git")
        .args(&["-C", &query.path, "branch", "--show-current"])
        .output();

    match output {
        Ok(output) => {
            let branch = String::from_utf8_lossy(&output.stdout).trim().to_string();
            Ok(Json(serde_json::json!({ "branch": branch })))
        }
        Err(_) => Ok(Json(serde_json::json!({ "branch": null }))),
    }
}

#[derive(Debug, Serialize)]
pub struct GitBranch {
    pub name: String,
    pub current: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remote: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub upstream: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ahead: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub behind: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_commit: Option<String>,
}

async fn git_branches(Query(query): Query<GitPathQuery>) -> AppResult<Json<serde_json::Value>> {
    use std::process::Command;

    // Get local branches with verbose info
    let output = Command::new("git")
        .args(&["-C", &query.path, "branch", "-vv", "--format=%(HEAD)%(refname:short)|%(upstream:short)|%(upstream:track)|%(objectname:short)|%(subject)"])
        .output();

    match output {
        Ok(output) => {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let mut branches = vec![];

            for line in stdout.lines() {
                if line.is_empty() {
                    continue;
                }

                let current = line.starts_with('*');
                let line = line.trim_start_matches('*').trim_start_matches(' ');
                let parts: Vec<&str> = line.splitn(5, '|').collect();

                if parts.len() >= 1 {
                    let name = parts[0].to_string();
                    let upstream = if parts.len() > 1 && !parts[1].is_empty() {
                        Some(parts[1].to_string())
                    } else {
                        None
                    };

                    // Parse ahead/behind from track info like "[ahead 1, behind 2]"
                    let (ahead, behind) = if parts.len() > 2 {
                        parse_tracking_info(parts[2])
                    } else {
                        (None, None)
                    };

                    let last_commit = if parts.len() > 4 && !parts[4].is_empty() {
                        Some(parts[4].to_string())
                    } else {
                        None
                    };

                    branches.push(GitBranch {
                        name,
                        current,
                        remote: None,
                        upstream,
                        ahead,
                        behind,
                        last_commit,
                    });
                }
            }

            // Also get remote branches
            let remote_output = Command::new("git")
                .args(&[
                    "-C",
                    &query.path,
                    "branch",
                    "-r",
                    "--format=%(refname:short)|%(objectname:short)",
                ])
                .output();

            if let Ok(remote_output) = remote_output {
                let remote_stdout = String::from_utf8_lossy(&remote_output.stdout);
                for line in remote_stdout.lines() {
                    if line.is_empty() || line.contains("HEAD") {
                        continue;
                    }

                    let parts: Vec<&str> = line.splitn(2, '|').collect();
                    if parts.len() >= 1 {
                        let name = parts[0].to_string();
                        let remote_name = name.split('/').next().map(|s| s.to_string());

                        branches.push(GitBranch {
                            name,
                            current: false,
                            remote: remote_name,
                            upstream: None,
                            ahead: None,
                            behind: None,
                            last_commit: None,
                        });
                    }
                }
            }

            Ok(Json(serde_json::json!({ "branches": branches })))
        }
        Err(_) => Ok(Json(serde_json::json!({ "branches": [] }))),
    }
}

fn parse_tracking_info(track: &str) -> (Option<u32>, Option<u32>) {
    let mut ahead = None;
    let mut behind = None;

    // Format: [ahead N] or [behind N] or [ahead N, behind M] or [gone]
    let track = track.trim_matches(|c| c == '[' || c == ']');

    for part in track.split(',') {
        let part = part.trim();
        if part.starts_with("ahead ") {
            ahead = part[6..].trim().parse().ok();
        } else if part.starts_with("behind ") {
            behind = part[7..].trim().parse().ok();
        }
    }

    (ahead, behind)
}

#[derive(Debug, Deserialize)]
pub struct GitDiffQuery {
    pub path: String,
    pub file: String,
    #[serde(default)]
    pub staged: bool,
}

async fn git_diff(Query(query): Query<GitDiffQuery>) -> AppResult<Json<serde_json::Value>> {
    use std::process::Command;

    let mut args = vec!["-C", &query.path, "diff"];
    if query.staged {
        args.push("--cached");
    }
    args.push("--");
    args.push(&query.file);

    let output = Command::new("git").args(&args).output();

    match output {
        Ok(output) => {
            let diff = String::from_utf8_lossy(&output.stdout);
            let is_binary = diff.contains("Binary files") || diff.contains("GIT binary patch");
            let (hunks, additions, deletions) = parse_diff_with_stats(&diff);

            Ok(Json(serde_json::json!({
                "path": query.file,
                "hunks": hunks,
                "binary": is_binary,
                "additions": additions,
                "deletions": deletions,
            })))
        }
        Err(_) => Ok(Json(
            serde_json::json!({ "path": query.file, "hunks": [], "binary": false, "additions": 0, "deletions": 0 }),
        )),
    }
}

fn parse_diff_with_stats(diff: &str) -> (Vec<serde_json::Value>, usize, usize) {
    let mut hunks = vec![];
    let mut current_hunk: Option<serde_json::Value> = None;
    let mut lines: Vec<serde_json::Value> = vec![];
    let mut old_line = 0usize;
    let mut new_line = 0usize;
    let mut total_additions = 0usize;
    let mut total_deletions = 0usize;

    for line in diff.lines() {
        if line.starts_with("@@") {
            // Save previous hunk
            if let Some(mut hunk) = current_hunk.take() {
                hunk["lines"] = serde_json::json!(lines);
                hunks.push(hunk);
                lines = vec![];
            }

            // Parse hunk header: @@ -old,count +new,count @@
            current_hunk = Some(serde_json::json!({ "header": line }));

            // Extract line numbers
            if let Some(caps) = line.find("-") {
                let after_minus = &line[caps + 1..];
                if let Some(comma) = after_minus.find(',') {
                    old_line = after_minus[..comma].parse().unwrap_or(1);
                }
            }
            if let Some(caps) = line.find("+") {
                let after_plus = &line[caps + 1..];
                if let Some(comma) = after_plus.find(',') {
                    new_line = after_plus[..comma].parse().unwrap_or(1);
                } else if let Some(space) = after_plus.find(' ') {
                    new_line = after_plus[..space].parse().unwrap_or(1);
                }
            }
        } else if current_hunk.is_some() {
            let (line_type, content) = if line.starts_with('+') {
                total_additions += 1;
                ("addition", &line[1..])
            } else if line.starts_with('-') {
                total_deletions += 1;
                ("deletion", &line[1..])
            } else if line.starts_with(' ') {
                ("context", &line[1..])
            } else {
                ("context", line)
            };

            let mut entry = serde_json::json!({
                "type": line_type,
                "content": content,
            });

            match line_type {
                "addition" => {
                    entry["newLineNumber"] = serde_json::json!(new_line);
                    new_line += 1;
                }
                "deletion" => {
                    entry["oldLineNumber"] = serde_json::json!(old_line);
                    old_line += 1;
                }
                "context" => {
                    entry["oldLineNumber"] = serde_json::json!(old_line);
                    entry["newLineNumber"] = serde_json::json!(new_line);
                    old_line += 1;
                    new_line += 1;
                }
                _ => {}
            }

            lines.push(entry);
        }
    }

    // Save last hunk
    if let Some(mut hunk) = current_hunk {
        hunk["lines"] = serde_json::json!(lines);
        hunks.push(hunk);
    }

    (hunks, total_additions, total_deletions)
}

#[derive(Debug, Deserialize)]
pub struct GitBlameQuery {
    pub path: String,
    pub file: String,
}

async fn git_blame(Query(query): Query<GitBlameQuery>) -> AppResult<Json<serde_json::Value>> {
    use std::process::Command;

    let output = Command::new("git")
        .args(&["-C", &query.path, "blame", "--porcelain", &query.file])
        .output();

    match output {
        Ok(output) => {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let lines = parse_blame(&stdout);
            Ok(Json(serde_json::json!({ "lines": lines })))
        }
        Err(_) => Ok(Json(serde_json::json!({ "lines": [] }))),
    }
}

fn parse_blame(blame: &str) -> Vec<serde_json::Value> {
    let mut result = vec![];
    let mut current_commit: Option<serde_json::Value> = None;
    let mut line_number = 0usize;

    for line in blame.lines() {
        if line.len() == 40 && line.chars().all(|c| c.is_ascii_hexdigit())
            || (line.len() > 40
                && line.chars().take(40).all(|c| c.is_ascii_hexdigit())
                && line.chars().nth(40) == Some(' '))
        {
            // New commit line
            let hash = &line[..40];
            let parts: Vec<&str> = line[41..].split_whitespace().collect();
            line_number = parts
                .first()
                .and_then(|s| s.parse().ok())
                .unwrap_or(line_number + 1);

            current_commit = Some(serde_json::json!({
                "hash": hash,
                "shortHash": &hash[..8],
                "author": "",
                "email": "",
                "date": "",
                "message": "",
            }));
        } else if let Some(ref mut commit) = current_commit {
            if line.starts_with("author ") {
                commit["author"] = serde_json::json!(line[7..].to_string());
            } else if line.starts_with("author-mail ") {
                commit["email"] = serde_json::json!(
                    line[12..]
                        .trim_matches(|c| c == '<' || c == '>')
                        .to_string()
                );
            } else if line.starts_with("author-time ") {
                if let Ok(timestamp) = line[12..].parse::<i64>() {
                    commit["date"] = serde_json::json!(
                        chrono::DateTime::from_timestamp(timestamp, 0)
                            .map(|dt| dt.to_rfc3339())
                            .unwrap_or_default()
                    );
                }
            } else if line.starts_with("summary ") {
                commit["message"] = serde_json::json!(line[8..].to_string());
            } else if line.starts_with('\t') {
                // This is the actual code line
                if let Some(commit) = current_commit.take() {
                    result.push(serde_json::json!({
                        "lineNumber": line_number,
                        "content": &line[1..],
                        "commit": commit,
                    }));
                }
            }
        }
    }

    result
}

#[derive(Debug, Deserialize)]
pub struct GitLogQuery {
    pub path: String,
    #[serde(default = "default_log_limit")]
    pub limit: usize,
}

fn default_log_limit() -> usize {
    100
}

async fn git_log(Query(query): Query<GitLogQuery>) -> AppResult<Json<serde_json::Value>> {
    use std::process::Command;

    let limit = query.limit.min(500).to_string();

    // Get detailed commit information
    let output = Command::new("git")
        .args(&[
            "-C",
            &query.path,
            "log",
            &format!("-{}", limit),
            "--format=%H|%h|%s|%an|%ae|%aI|%P|%D",
        ])
        .output();

    match output {
        Ok(output) => {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let commits: Vec<serde_json::Value> = stdout
                .lines()
                .filter_map(|line| {
                    let parts: Vec<&str> = line.splitn(8, '|').collect();
                    if parts.len() >= 6 {
                        let hash = parts[0];
                        let short_hash = parts[1];
                        let message = parts[2];
                        let author = parts[3];
                        let email = parts[4];
                        let date = parts[5];
                        let parents: Vec<&str> = if parts.len() > 6 && !parts[6].is_empty() {
                            parts[6].split_whitespace().collect()
                        } else {
                            vec![]
                        };
                        let refs_str = if parts.len() > 7 { parts[7] } else { "" };

                        // Parse refs (branches, tags)
                        let refs: Vec<serde_json::Value> = refs_str
                            .split(',')
                            .map(|r| r.trim())
                            .filter(|r| !r.is_empty())
                            .map(|r| {
                                let (ref_type, name, is_head) = if r.starts_with("HEAD -> ") {
                                    ("head", r.strip_prefix("HEAD -> ").unwrap_or(r), true)
                                } else if r.starts_with("tag: ") {
                                    ("tag", r.strip_prefix("tag: ").unwrap_or(r), false)
                                } else if r.starts_with("origin/") || r.contains("/") {
                                    ("remote", r, false)
                                } else if r == "HEAD" {
                                    return serde_json::json!(null);
                                } else {
                                    ("branch", r, false)
                                };
                                serde_json::json!({
                                    "name": name,
                                    "type": ref_type,
                                    "isHead": is_head,
                                })
                            })
                            .filter(|v| !v.is_null())
                            .collect();

                        Some(serde_json::json!({
                            "hash": hash,
                            "shortHash": short_hash,
                            "message": message,
                            "author": author,
                            "email": email,
                            "date": date,
                            "timestamp": chrono::DateTime::parse_from_rfc3339(date)
                                .map(|dt| dt.timestamp())
                                .unwrap_or(0),
                            "parents": parents,
                            "refs": refs,
                            "isMerge": parents.len() > 1,
                        }))
                    } else {
                        None
                    }
                })
                .collect();
            Ok(Json(serde_json::json!({ "commits": commits })))
        }
        Err(_) => Ok(Json(serde_json::json!({ "commits": [] }))),
    }
}

#[derive(Debug, Deserialize)]
pub struct GitStageRequest {
    pub path: String,
    pub files: Vec<String>,
}

async fn git_stage(Json(req): Json<GitStageRequest>) -> AppResult<Json<serde_json::Value>> {
    use std::process::Command;

    for file in &req.files {
        let _ = Command::new("git")
            .args(&["-C", &req.path, "add", file])
            .output();
    }

    Ok(Json(serde_json::json!({ "success": true })))
}

async fn git_unstage(Json(req): Json<GitStageRequest>) -> AppResult<Json<serde_json::Value>> {
    use std::process::Command;

    for file in &req.files {
        let _ = Command::new("git")
            .args(&["-C", &req.path, "restore", "--staged", file])
            .output();
    }

    Ok(Json(serde_json::json!({ "success": true })))
}

#[derive(Debug, Deserialize)]
pub struct GitPathRequest {
    pub path: String,
}

async fn git_stage_all(Json(req): Json<GitPathRequest>) -> AppResult<Json<serde_json::Value>> {
    use std::process::Command;

    let _ = Command::new("git")
        .args(&["-C", &req.path, "add", "-A"])
        .output();

    Ok(Json(serde_json::json!({ "success": true })))
}

async fn git_unstage_all(Json(req): Json<GitPathRequest>) -> AppResult<Json<serde_json::Value>> {
    use std::process::Command;

    let _ = Command::new("git")
        .args(&["-C", &req.path, "reset", "HEAD"])
        .output();

    Ok(Json(serde_json::json!({ "success": true })))
}

#[derive(Debug, Deserialize)]
pub struct GitCommitRequest {
    pub path: String,
    pub message: String,
}

async fn git_commit(Json(req): Json<GitCommitRequest>) -> AppResult<Json<serde_json::Value>> {
    use std::process::Command;

    let output = Command::new("git")
        .args(&["-C", &req.path, "commit", "-m", &req.message])
        .output();

    match output {
        Ok(output) => {
            let success = output.status.success();
            Ok(Json(serde_json::json!({ "success": success })))
        }
        Err(_) => Ok(Json(serde_json::json!({ "success": false }))),
    }
}

#[derive(Debug, Deserialize)]
pub struct GitCheckoutRequest {
    pub path: String,
    pub branch: String,
}

async fn git_checkout(Json(req): Json<GitCheckoutRequest>) -> AppResult<Json<serde_json::Value>> {
    use std::process::Command;

    let output = Command::new("git")
        .args(&["-C", &req.path, "checkout", &req.branch])
        .output();

    match output {
        Ok(output) => {
            let success = output.status.success();
            let stderr = String::from_utf8_lossy(&output.stderr).to_string();
            Ok(Json(
                serde_json::json!({ "success": success, "error": if success { serde_json::Value::Null } else { serde_json::json!(stderr) } }),
            ))
        }
        Err(e) => Ok(Json(
            serde_json::json!({ "success": false, "error": e.to_string() }),
        )),
    }
}

// Git Push
async fn git_push(Json(req): Json<GitPathRequest>) -> AppResult<Json<serde_json::Value>> {
    use std::process::Command;

    let output = Command::new("git")
        .args(&["-C", &req.path, "push"])
        .output();

    match output {
        Ok(output) => {
            let success = output.status.success();
            let stderr = String::from_utf8_lossy(&output.stderr).to_string();
            let stdout = String::from_utf8_lossy(&output.stdout).to_string();
            Ok(Json(serde_json::json!({
                "success": success,
                "message": if success { stdout } else { stderr.clone() },
                "error": if success { serde_json::Value::Null } else { serde_json::json!(stderr) }
            })))
        }
        Err(e) => Ok(Json(
            serde_json::json!({ "success": false, "error": e.to_string() }),
        )),
    }
}

// Git Pull
async fn git_pull(Json(req): Json<GitPathRequest>) -> AppResult<Json<serde_json::Value>> {
    use std::process::Command;

    let output = Command::new("git")
        .args(&["-C", &req.path, "pull"])
        .output();

    match output {
        Ok(output) => {
            let success = output.status.success();
            let stderr = String::from_utf8_lossy(&output.stderr).to_string();
            let stdout = String::from_utf8_lossy(&output.stdout).to_string();
            Ok(Json(serde_json::json!({
                "success": success,
                "message": if success { stdout } else { stderr.clone() },
                "error": if success { serde_json::Value::Null } else { serde_json::json!(stderr) }
            })))
        }
        Err(e) => Ok(Json(
            serde_json::json!({ "success": false, "error": e.to_string() }),
        )),
    }
}

// Git Fetch
async fn git_fetch(Json(req): Json<GitPathRequest>) -> AppResult<Json<serde_json::Value>> {
    use std::process::Command;

    let output = Command::new("git")
        .args(&["-C", &req.path, "fetch", "--all", "--prune"])
        .output();

    match output {
        Ok(output) => {
            let success = output.status.success();
            let stderr = String::from_utf8_lossy(&output.stderr).to_string();
            Ok(Json(serde_json::json!({
                "success": success,
                "error": if success { serde_json::Value::Null } else { serde_json::json!(stderr) }
            })))
        }
        Err(e) => Ok(Json(
            serde_json::json!({ "success": false, "error": e.to_string() }),
        )),
    }
}

// Git Discard Changes
async fn git_discard(Json(req): Json<GitStageRequest>) -> AppResult<Json<serde_json::Value>> {
    use std::process::Command;

    let mut errors = vec![];

    for file in &req.files {
        // First try to restore tracked files
        let restore_output = Command::new("git")
            .args(&["-C", &req.path, "checkout", "--", file])
            .output();

        // If that fails (e.g., untracked file), try to clean
        if let Ok(output) = restore_output {
            if !output.status.success() {
                // Try removing untracked file
                let clean_output = Command::new("git")
                    .args(&["-C", &req.path, "clean", "-fd", "--", file])
                    .output();

                if let Ok(clean_out) = clean_output {
                    if !clean_out.status.success() {
                        errors.push(format!("Failed to discard {}", file));
                    }
                }
            }
        } else {
            errors.push(format!("Failed to discard {}", file));
        }
    }

    Ok(Json(serde_json::json!({
        "success": errors.is_empty(),
        "errors": errors
    })))
}

// Create Branch
#[derive(Debug, Deserialize)]
pub struct GitCreateBranchRequest {
    pub path: String,
    pub name: String,
    #[serde(default)]
    pub start_point: Option<String>,
    #[serde(default)]
    pub checkout: bool,
}

async fn git_create_branch(
    Json(req): Json<GitCreateBranchRequest>,
) -> AppResult<Json<serde_json::Value>> {
    use std::process::Command;

    let mut args = vec!["-C", &req.path];

    if req.checkout {
        args.extend(&["checkout", "-b", &req.name]);
    } else {
        args.extend(&["branch", &req.name]);
    }

    if let Some(ref start) = req.start_point {
        args.push(start);
    }

    let output = Command::new("git").args(&args).output();

    match output {
        Ok(output) => {
            let success = output.status.success();
            let stderr = String::from_utf8_lossy(&output.stderr).to_string();
            Ok(Json(serde_json::json!({
                "success": success,
                "error": if success { serde_json::Value::Null } else { serde_json::json!(stderr) }
            })))
        }
        Err(e) => Ok(Json(
            serde_json::json!({ "success": false, "error": e.to_string() }),
        )),
    }
}

// Delete Branch
#[derive(Debug, Deserialize)]
pub struct GitDeleteBranchRequest {
    pub path: String,
    pub name: String,
    #[serde(default)]
    pub force: bool,
}

async fn git_delete_branch(
    Json(req): Json<GitDeleteBranchRequest>,
) -> AppResult<Json<serde_json::Value>> {
    use std::process::Command;

    let delete_flag = if req.force { "-D" } else { "-d" };

    let output = Command::new("git")
        .args(&["-C", &req.path, "branch", delete_flag, &req.name])
        .output();

    match output {
        Ok(output) => {
            let success = output.status.success();
            let stderr = String::from_utf8_lossy(&output.stderr).to_string();
            Ok(Json(serde_json::json!({
                "success": success,
                "error": if success { serde_json::Value::Null } else { serde_json::json!(stderr) }
            })))
        }
        Err(e) => Ok(Json(
            serde_json::json!({ "success": false, "error": e.to_string() }),
        )),
    }
}

// Merge Branch
#[derive(Debug, Deserialize)]
pub struct GitMergeRequest {
    pub path: String,
    pub branch: String,
    #[serde(default)]
    pub no_ff: bool,
    #[serde(default)]
    pub message: Option<String>,
}

async fn git_merge(Json(req): Json<GitMergeRequest>) -> AppResult<Json<serde_json::Value>> {
    use std::process::Command;

    let mut args = vec!["-C".to_string(), req.path.clone(), "merge".to_string()];

    if req.no_ff {
        args.push("--no-ff".to_string());
    }

    if let Some(ref msg) = req.message {
        args.push("-m".to_string());
        args.push(msg.clone());
    }

    args.push(req.branch.clone());

    let output = Command::new("git").args(&args).output();

    match output {
        Ok(output) => {
            let success = output.status.success();
            let stderr = String::from_utf8_lossy(&output.stderr).to_string();
            let stdout = String::from_utf8_lossy(&output.stdout).to_string();

            // Check if there are conflicts
            let has_conflicts = stderr.contains("CONFLICT") || stdout.contains("CONFLICT");

            Ok(Json(serde_json::json!({
                "success": success && !has_conflicts,
                "hasConflicts": has_conflicts,
                "message": stdout,
                "error": if success && !has_conflicts { serde_json::Value::Null } else { serde_json::json!(stderr) }
            })))
        }
        Err(e) => Ok(Json(
            serde_json::json!({ "success": false, "error": e.to_string() }),
        )),
    }
}

// Stash List
async fn git_stash_list(Query(query): Query<GitPathQuery>) -> AppResult<Json<serde_json::Value>> {
    use std::process::Command;

    let output = Command::new("git")
        .args(&["-C", &query.path, "stash", "list", "--format=%gd|%H|%s|%aI"])
        .output();

    match output {
        Ok(output) => {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let stashes: Vec<serde_json::Value> = stdout
                .lines()
                .enumerate()
                .filter_map(|(idx, line)| {
                    let parts: Vec<&str> = line.splitn(4, '|').collect();
                    if parts.len() >= 4 {
                        let stash_ref = parts[0];
                        let oid = parts[1];
                        let message = parts[2];
                        let date = parts[3];

                        // Extract branch from message like "WIP on main: abc123 message"
                        let branch = message
                            .strip_prefix("WIP on ")
                            .or_else(|| message.strip_prefix("On "))
                            .and_then(|s| s.split(':').next())
                            .map(|s| s.to_string());

                        let timestamp = chrono::DateTime::parse_from_rfc3339(date)
                            .map(|dt| dt.timestamp())
                            .unwrap_or(0);

                        Some(serde_json::json!({
                            "index": idx,
                            "ref": stash_ref,
                            "oid": oid,
                            "shortOid": &oid[..8.min(oid.len())],
                            "message": message,
                            "branch": branch,
                            "date": date,
                            "timestamp": timestamp,
                        }))
                    } else {
                        None
                    }
                })
                .collect();
            Ok(Json(serde_json::json!({ "stashes": stashes })))
        }
        Err(_) => Ok(Json(serde_json::json!({ "stashes": [] }))),
    }
}

// Stash Create
#[derive(Debug, Deserialize)]
pub struct GitStashCreateRequest {
    pub path: String,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default = "default_true")]
    pub include_untracked: bool,
}

fn default_true() -> bool {
    true
}

async fn git_stash_create(
    Json(req): Json<GitStashCreateRequest>,
) -> AppResult<Json<serde_json::Value>> {
    use std::process::Command;

    let mut args = vec!["-C", &req.path, "stash", "push"];

    if req.include_untracked {
        args.push("-u");
    }

    if let Some(ref msg) = req.message {
        args.push("-m");
        args.push(msg);
    }

    let output = Command::new("git").args(&args).output();

    match output {
        Ok(output) => {
            let success = output.status.success();
            let stderr = String::from_utf8_lossy(&output.stderr).to_string();
            let stdout = String::from_utf8_lossy(&output.stdout).to_string();

            // Check if there was nothing to stash
            let no_changes =
                stdout.contains("No local changes") || stderr.contains("No local changes");

            Ok(Json(serde_json::json!({
                "success": success,
                "noChanges": no_changes,
                "message": stdout,
                "error": if success { serde_json::Value::Null } else { serde_json::json!(stderr) }
            })))
        }
        Err(e) => Ok(Json(
            serde_json::json!({ "success": false, "error": e.to_string() }),
        )),
    }
}

// Stash Apply
#[derive(Debug, Deserialize)]
pub struct GitStashIndexRequest {
    pub path: String,
    #[serde(default)]
    pub index: usize,
}

async fn git_stash_apply(
    Json(req): Json<GitStashIndexRequest>,
) -> AppResult<Json<serde_json::Value>> {
    use std::process::Command;

    let stash_ref = format!("stash@{{{}}}", req.index);

    let output = Command::new("git")
        .args(&["-C", &req.path, "stash", "apply", &stash_ref])
        .output();

    match output {
        Ok(output) => {
            let success = output.status.success();
            let stderr = String::from_utf8_lossy(&output.stderr).to_string();
            let has_conflicts = stderr.contains("CONFLICT");

            Ok(Json(serde_json::json!({
                "success": success && !has_conflicts,
                "hasConflicts": has_conflicts,
                "error": if success && !has_conflicts { serde_json::Value::Null } else { serde_json::json!(stderr) }
            })))
        }
        Err(e) => Ok(Json(
            serde_json::json!({ "success": false, "error": e.to_string() }),
        )),
    }
}

// Stash Pop
async fn git_stash_pop(
    Json(req): Json<GitStashIndexRequest>,
) -> AppResult<Json<serde_json::Value>> {
    use std::process::Command;

    let stash_ref = format!("stash@{{{}}}", req.index);

    let output = Command::new("git")
        .args(&["-C", &req.path, "stash", "pop", &stash_ref])
        .output();

    match output {
        Ok(output) => {
            let success = output.status.success();
            let stderr = String::from_utf8_lossy(&output.stderr).to_string();
            let has_conflicts = stderr.contains("CONFLICT");

            Ok(Json(serde_json::json!({
                "success": success && !has_conflicts,
                "hasConflicts": has_conflicts,
                "error": if success && !has_conflicts { serde_json::Value::Null } else { serde_json::json!(stderr) }
            })))
        }
        Err(e) => Ok(Json(
            serde_json::json!({ "success": false, "error": e.to_string() }),
        )),
    }
}

// Stash Drop
async fn git_stash_drop(
    Json(req): Json<GitStashIndexRequest>,
) -> AppResult<Json<serde_json::Value>> {
    use std::process::Command;

    let stash_ref = format!("stash@{{{}}}", req.index);

    let output = Command::new("git")
        .args(&["-C", &req.path, "stash", "drop", &stash_ref])
        .output();

    match output {
        Ok(output) => {
            let success = output.status.success();
            let stderr = String::from_utf8_lossy(&output.stderr).to_string();
            Ok(Json(serde_json::json!({
                "success": success,
                "error": if success { serde_json::Value::Null } else { serde_json::json!(stderr) }
            })))
        }
        Err(e) => Ok(Json(
            serde_json::json!({ "success": false, "error": e.to_string() }),
        )),
    }
}

// ============================================================================
// AI Endpoints
// ============================================================================

#[derive(Debug, Deserialize)]
pub struct AiInlineRequest {
    pub prompt: String,
    pub code: String,
    pub action: Option<String>,
}

/// Handle AI inline code transformation requests.
///
/// This endpoint is a placeholder for future AI-powered code transformation.
/// Currently returns an error indicating the feature is not yet available.
/// Full implementation requires LLM provider integration from cortex-engine.
async fn ai_inline(
    State(_state): State<Arc<AppState>>,
    Json(_req): Json<AiInlineRequest>,
) -> AppResult<Json<serde_json::Value>> {
    // AI inline transformation requires LLM provider integration.
    // This feature is available through the TUI (cargo run --bin cortex).
    Err(AppError::NotImplemented(
        "AI inline transformation is not yet available via API. Please use the CLI/TUI for AI-powered code transformations.".to_string(),
    ))
}

#[derive(Debug, Deserialize)]
pub struct AiPredictRequest {
    pub content: String,
    pub language: String,
    pub cursor: serde_json::Value,
    pub file_path: Option<String>,
}

/// Handle AI code prediction/completion requests.
///
/// This endpoint is a placeholder for future AI-powered code prediction.
/// Currently returns an error indicating the feature is not yet available.
/// Full implementation requires LLM provider integration from cortex-engine.
async fn ai_predict(
    State(_state): State<Arc<AppState>>,
    Json(_req): Json<AiPredictRequest>,
) -> AppResult<Json<serde_json::Value>> {
    // AI prediction requires LLM provider integration.
    // This feature is available through the TUI (cargo run --bin cortex).
    Err(AppError::NotImplemented(
        "AI prediction is not yet available via API. Please use the CLI/TUI for AI-powered completions.".to_string(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_status() {
        assert_eq!(format_status(&SessionStatus::Active), "active");
        assert_eq!(format_status(&SessionStatus::Processing), "processing");
        assert_eq!(
            format_status(&SessionStatus::Error("test".into())),
            "error: test"
        );
    }
}
