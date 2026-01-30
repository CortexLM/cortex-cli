#![allow(clippy::type_complexity)]
//! Cortex MCP Server - Model Context Protocol server implementation.
//!
//! This crate provides a complete MCP server implementation that can:
//! - Register and serve tools, resources, and prompts
//! - Handle tool invocations with proper error handling
//! - Support stdio and HTTP transports
//! - Integrate with cortex-core for tool execution
//!
//! # Example
//! ```rust,no_run
//! use cortex_mcp_server::{McpServer, McpServerBuilder, ToolHandler};
//! use cortex_mcp_types::{CallToolResult, Tool, ToolInputSchema};
//!
//! #[tokio::main]
//! async fn main() -> anyhow::Result<()> {
//!     let server = McpServerBuilder::new("my-server", "1.0.0")
//!         .tool(Tool::new("hello", "Say hello"))
//!         .build()?;
//!     
//!     // Run with stdio transport
//!     server.run_stdio().await
//! }
//! ```

use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use anyhow::{Context, Result, anyhow};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::{RwLock, oneshot};
use tracing::{debug, error, info, warn};

use cortex_mcp_types::{
    CallToolParams, CallToolResult, CancelledNotification, GetPromptParams, GetPromptResult,
    Implementation, InitializeParams, InitializeResult, JsonRpcError, JsonRpcNotification,
    JsonRpcRequest, JsonRpcResponse, ListPromptsResult, ListResourcesResult, ListToolsResult,
    LogLevel, LogMessage, Prompt, ReadResourceParams, ReadResourceResult, RequestId, Resource,
    ResourceContent, ServerCapabilities, SetLogLevelParams, Tool, methods,
};

// ============================================================================
// Tool Handler Trait
// ============================================================================

/// Trait for implementing custom tool handlers.
#[async_trait::async_trait]
pub trait ToolHandler: Send + Sync {
    /// Get the tool definition.
    fn tool(&self) -> Tool;

    /// Execute the tool with given arguments.
    async fn execute(&self, arguments: Value) -> Result<CallToolResult>;
}

/// A simple function-based tool handler.
pub struct FnToolHandler<F>
where
    F: Fn(Value) -> Result<CallToolResult> + Send + Sync,
{
    tool: Tool,
    handler: F,
}

impl<F> FnToolHandler<F>
where
    F: Fn(Value) -> Result<CallToolResult> + Send + Sync,
{
    /// Create a new function-based tool handler.
    pub fn new(tool: Tool, handler: F) -> Self {
        Self { tool, handler }
    }
}

#[async_trait::async_trait]
impl<F> ToolHandler for FnToolHandler<F>
where
    F: Fn(Value) -> Result<CallToolResult> + Send + Sync,
{
    fn tool(&self) -> Tool {
        self.tool.clone()
    }

    async fn execute(&self, arguments: Value) -> Result<CallToolResult> {
        (self.handler)(arguments)
    }
}

/// An async function-based tool handler.
pub struct AsyncToolHandler<F, Fut>
where
    F: Fn(Value) -> Fut + Send + Sync,
    Fut: std::future::Future<Output = Result<CallToolResult>> + Send,
{
    tool: Tool,
    handler: F,
}

impl<F, Fut> AsyncToolHandler<F, Fut>
where
    F: Fn(Value) -> Fut + Send + Sync,
    Fut: std::future::Future<Output = Result<CallToolResult>> + Send,
{
    /// Create a new async tool handler.
    pub fn new(tool: Tool, handler: F) -> Self {
        Self { tool, handler }
    }
}

#[async_trait::async_trait]
impl<F, Fut> ToolHandler for AsyncToolHandler<F, Fut>
where
    F: Fn(Value) -> Fut + Send + Sync,
    Fut: std::future::Future<Output = Result<CallToolResult>> + Send,
{
    fn tool(&self) -> Tool {
        self.tool.clone()
    }

    async fn execute(&self, arguments: Value) -> Result<CallToolResult> {
        (self.handler)(arguments).await
    }
}

// ============================================================================
// Resource Provider Trait
// ============================================================================

/// Trait for implementing resource providers.
#[async_trait::async_trait]
pub trait ResourceProvider: Send + Sync {
    /// List available resources.
    async fn list(&self) -> Result<Vec<Resource>>;

    /// Read a resource by URI.
    async fn read(&self, uri: &str) -> Result<ResourceContent>;
}

/// A static resource provider with predefined resources.
pub struct StaticResourceProvider {
    resources: HashMap<String, (Resource, String)>,
}

impl StaticResourceProvider {
    /// Create a new static resource provider.
    pub fn new() -> Self {
        Self {
            resources: HashMap::new(),
        }
    }

    /// Add a text resource.
    pub fn add_text(&mut self, resource: Resource, content: impl Into<String>) {
        let uri = resource.uri.clone();
        self.resources.insert(uri, (resource, content.into()));
    }
}

impl Default for StaticResourceProvider {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait::async_trait]
impl ResourceProvider for StaticResourceProvider {
    async fn list(&self) -> Result<Vec<Resource>> {
        Ok(self.resources.values().map(|(r, _)| r.clone()).collect())
    }

    async fn read(&self, uri: &str) -> Result<ResourceContent> {
        self.resources
            .get(uri)
            .map(|(r, content)| ResourceContent::text(&r.uri, content))
            .ok_or_else(|| anyhow!("Resource not found: {uri}"))
    }
}

// ============================================================================
// Prompt Provider Trait
// ============================================================================

/// Trait for implementing prompt providers.
#[async_trait::async_trait]
pub trait PromptProvider: Send + Sync {
    /// List available prompts.
    async fn list(&self) -> Result<Vec<Prompt>>;

    /// Get a prompt with arguments.
    async fn get(
        &self,
        name: &str,
        arguments: Option<HashMap<String, String>>,
    ) -> Result<GetPromptResult>;
}

/// A static prompt provider with predefined prompts.
pub struct StaticPromptProvider {
    prompts: HashMap<
        String,
        (
            Prompt,
            Box<dyn Fn(Option<HashMap<String, String>>) -> GetPromptResult + Send + Sync>,
        ),
    >,
}

impl StaticPromptProvider {
    /// Create a new static prompt provider.
    pub fn new() -> Self {
        Self {
            prompts: HashMap::new(),
        }
    }

    /// Add a prompt with a handler.
    pub fn add<F>(&mut self, prompt: Prompt, handler: F)
    where
        F: Fn(Option<HashMap<String, String>>) -> GetPromptResult + Send + Sync + 'static,
    {
        let name = prompt.name.clone();
        self.prompts.insert(name, (prompt, Box::new(handler)));
    }
}

impl Default for StaticPromptProvider {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait::async_trait]
impl PromptProvider for StaticPromptProvider {
    async fn list(&self) -> Result<Vec<Prompt>> {
        Ok(self.prompts.values().map(|(p, _)| p.clone()).collect())
    }

    async fn get(
        &self,
        name: &str,
        arguments: Option<HashMap<String, String>>,
    ) -> Result<GetPromptResult> {
        self.prompts
            .get(name)
            .map(|(_, handler)| handler(arguments))
            .ok_or_else(|| anyhow!("Prompt not found: {name}"))
    }
}

// ============================================================================
// MCP Server
// ============================================================================

/// MCP server state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerState {
    /// Server is not initialized.
    Uninitialized,
    /// Server is initializing.
    Initializing,
    /// Server is ready to handle requests.
    Ready,
    /// Server is shutting down.
    ShuttingDown,
    /// Server has stopped.
    Stopped,
}

/// MCP Server implementation.
pub struct McpServer {
    /// Server implementation info.
    info: Implementation,
    /// Server capabilities.
    capabilities: ServerCapabilities,
    /// Registered tool handlers.
    tools: RwLock<HashMap<String, Arc<dyn ToolHandler>>>,
    /// Resource provider.
    resource_provider: RwLock<Option<Arc<dyn ResourceProvider>>>,
    /// Prompt provider.
    prompt_provider: RwLock<Option<Arc<dyn PromptProvider>>>,
    /// Current log level.
    log_level: RwLock<LogLevel>,
    /// Server state.
    state: RwLock<ServerState>,
    /// Whether the server is running.
    running: AtomicBool,
    /// Request ID counter.
    request_id: AtomicU64,
    /// Pending requests for cancellation.
    pending_requests: RwLock<HashMap<String, oneshot::Sender<()>>>,
    /// Client info (set after initialization).
    client_info: RwLock<Option<Implementation>>,
    /// Protocol version negotiated.
    protocol_version: RwLock<Option<String>>,
    /// Optional instructions for clients.
    instructions: Option<String>,
}

impl McpServer {
    /// Create a new MCP server.
    pub fn new(info: Implementation, capabilities: ServerCapabilities) -> Self {
        Self {
            info,
            capabilities,
            tools: RwLock::new(HashMap::new()),
            resource_provider: RwLock::new(None),
            prompt_provider: RwLock::new(None),
            log_level: RwLock::new(LogLevel::Info),
            state: RwLock::new(ServerState::Uninitialized),
            running: AtomicBool::new(false),
            request_id: AtomicU64::new(1),
            pending_requests: RwLock::new(HashMap::new()),
            client_info: RwLock::new(None),
            protocol_version: RwLock::new(None),
            instructions: None,
        }
    }

    /// Get server info.
    pub fn info(&self) -> &Implementation {
        &self.info
    }

    /// Get server capabilities.
    pub fn capabilities(&self) -> &ServerCapabilities {
        &self.capabilities
    }

    /// Get current state.
    pub async fn state(&self) -> ServerState {
        *self.state.read().await
    }

    /// Check if server is running.
    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    /// Register a tool handler.
    pub async fn register_tool(&self, handler: Arc<dyn ToolHandler>) {
        let tool = handler.tool();
        let name = tool.name.clone();
        self.tools.write().await.insert(name.clone(), handler);
        debug!(tool = %name, "Registered tool");
    }

    /// Register multiple tool handlers.
    pub async fn register_tools(&self, handlers: Vec<Arc<dyn ToolHandler>>) {
        for handler in handlers {
            self.register_tool(handler).await;
        }
    }

    /// Set the resource provider.
    pub async fn set_resource_provider(&self, provider: Arc<dyn ResourceProvider>) {
        *self.resource_provider.write().await = Some(provider);
    }

    /// Set the prompt provider.
    pub async fn set_prompt_provider(&self, provider: Arc<dyn PromptProvider>) {
        *self.prompt_provider.write().await = Some(provider);
    }

    /// Get all registered tools.
    pub async fn tools(&self) -> Vec<Tool> {
        self.tools.read().await.values().map(|h| h.tool()).collect()
    }

    /// Get current log level.
    pub async fn log_level(&self) -> LogLevel {
        *self.log_level.read().await
    }

    /// Set log level.
    pub async fn set_log_level(&self, level: LogLevel) {
        *self.log_level.write().await = level;
    }

    /// Generate a new request ID.
    pub fn next_request_id(&self) -> RequestId {
        RequestId::Number(self.request_id.fetch_add(1, Ordering::SeqCst) as i64)
    }

    // ========================================================================
    // Request Handlers
    // ========================================================================

    /// Handle a JSON-RPC request.
    pub async fn handle_request(&self, request: JsonRpcRequest) -> JsonRpcResponse {
        debug!(method = %request.method, id = %request.id, "Handling request");

        let result = match request.method.as_str() {
            methods::INITIALIZE => self.handle_initialize(request.params).await,
            methods::PING => Ok(json!({})),
            methods::TOOLS_LIST => self.handle_list_tools().await,
            methods::TOOLS_CALL => self.handle_call_tool(request.params).await,
            methods::RESOURCES_LIST => self.handle_list_resources().await,
            methods::RESOURCES_READ => self.handle_read_resource(request.params).await,
            methods::PROMPTS_LIST => self.handle_list_prompts().await,
            methods::PROMPTS_GET => self.handle_get_prompt(request.params).await,
            methods::LOGGING_SET_LEVEL => self.handle_set_log_level(request.params).await,
            methods::ROOTS_LIST => self.handle_list_roots().await,
            _ => Err(JsonRpcError::method_not_found(&request.method)),
        };

        match result {
            Ok(value) => JsonRpcResponse::success(request.id, value),
            Err(error) => JsonRpcResponse::error(request.id, error),
        }
    }

    /// Handle a JSON-RPC notification.
    pub async fn handle_notification(&self, notification: JsonRpcNotification) {
        debug!(method = %notification.method, "Handling notification");

        match notification.method.as_str() {
            methods::INITIALIZED => {
                *self.state.write().await = ServerState::Ready;
                info!("Server initialized and ready");
            }
            methods::CANCELLED => {
                if let Some(params) = notification.params
                    && let Ok(cancelled) = serde_json::from_value::<CancelledNotification>(params)
                {
                    self.handle_cancellation(cancelled).await;
                }
            }
            methods::ROOTS_LIST_CHANGED => {
                debug!("Roots list changed notification received");
            }
            _ => {
                warn!(method = %notification.method, "Unknown notification");
            }
        }
    }

    async fn handle_initialize(&self, params: Option<Value>) -> Result<Value, JsonRpcError> {
        // Check state
        let current_state = *self.state.read().await;
        if current_state != ServerState::Uninitialized {
            return Err(JsonRpcError::invalid_request("Server already initialized"));
        }

        *self.state.write().await = ServerState::Initializing;

        // Parse params
        let init_params: InitializeParams = params
            .map(serde_json::from_value)
            .transpose()
            .map_err(|e| JsonRpcError::invalid_params(format!("Invalid params: {e}")))?
            .unwrap_or_default();

        // Store client info
        *self.client_info.write().await = Some(init_params.client_info.clone());
        *self.protocol_version.write().await = Some(init_params.protocol_version.clone());

        info!(
            client = %init_params.client_info.name,
            version = %init_params.client_info.version,
            protocol = %init_params.protocol_version,
            "Client connected"
        );

        // Build result
        let result = InitializeResult {
            protocol_version: cortex_mcp_types::PROTOCOL_VERSION.to_string(),
            capabilities: self.capabilities.clone(),
            server_info: self.info.clone(),
            instructions: self.instructions.clone(),
        };

        serde_json::to_value(result).map_err(|e| JsonRpcError::internal_error(e.to_string()))
    }

    async fn handle_list_tools(&self) -> Result<Value, JsonRpcError> {
        let tools = self.tools().await;
        let result = ListToolsResult::new(tools);
        serde_json::to_value(result).map_err(|e| JsonRpcError::internal_error(e.to_string()))
    }

    async fn handle_call_tool(&self, params: Option<Value>) -> Result<Value, JsonRpcError> {
        let call_params: CallToolParams = params
            .ok_or_else(|| JsonRpcError::invalid_params("Missing params"))?
            .pipe(serde_json::from_value)
            .map_err(|e| JsonRpcError::invalid_params(format!("Invalid params: {e}")))?;

        debug!(tool = %call_params.name, "Calling tool");

        // Get handler
        let handlers = self.tools.read().await;
        let handler = handlers.get(&call_params.name).cloned().ok_or_else(|| {
            JsonRpcError::invalid_params(format!("Unknown tool: {}", call_params.name))
        })?;
        drop(handlers);

        // Execute tool
        let arguments = call_params.arguments.unwrap_or(json!({}));
        let result = handler.execute(arguments).await;

        match result {
            Ok(call_result) => serde_json::to_value(call_result)
                .map_err(|e| JsonRpcError::internal_error(e.to_string())),
            Err(e) => {
                let error_result = CallToolResult::error(e.to_string());
                serde_json::to_value(error_result)
                    .map_err(|e| JsonRpcError::internal_error(e.to_string()))
            }
        }
    }

    async fn handle_list_resources(&self) -> Result<Value, JsonRpcError> {
        let provider = self.resource_provider.read().await;
        let resources = match provider.as_ref() {
            Some(p) => p
                .list()
                .await
                .map_err(|e| JsonRpcError::internal_error(e.to_string()))?,
            None => Vec::new(),
        };
        let result = ListResourcesResult::new(resources);
        serde_json::to_value(result).map_err(|e| JsonRpcError::internal_error(e.to_string()))
    }

    async fn handle_read_resource(&self, params: Option<Value>) -> Result<Value, JsonRpcError> {
        let read_params: ReadResourceParams = params
            .ok_or_else(|| JsonRpcError::invalid_params("Missing params"))?
            .pipe(serde_json::from_value)
            .map_err(|e| JsonRpcError::invalid_params(format!("Invalid params: {e}")))?;

        let provider = self.resource_provider.read().await;
        let content = match provider.as_ref() {
            Some(p) => p
                .read(&read_params.uri)
                .await
                .map_err(|e| JsonRpcError::invalid_params(e.to_string()))?,
            None => {
                return Err(JsonRpcError::invalid_params(format!(
                    "Resource not found: {}",
                    read_params.uri
                )));
            }
        };

        let result = ReadResourceResult {
            contents: vec![content],
        };
        serde_json::to_value(result).map_err(|e| JsonRpcError::internal_error(e.to_string()))
    }

    async fn handle_list_prompts(&self) -> Result<Value, JsonRpcError> {
        let provider = self.prompt_provider.read().await;
        let prompts = match provider.as_ref() {
            Some(p) => p
                .list()
                .await
                .map_err(|e| JsonRpcError::internal_error(e.to_string()))?,
            None => Vec::new(),
        };
        let result = ListPromptsResult::new(prompts);
        serde_json::to_value(result).map_err(|e| JsonRpcError::internal_error(e.to_string()))
    }

    async fn handle_get_prompt(&self, params: Option<Value>) -> Result<Value, JsonRpcError> {
        let get_params: GetPromptParams = params
            .ok_or_else(|| JsonRpcError::invalid_params("Missing params"))?
            .pipe(serde_json::from_value)
            .map_err(|e| JsonRpcError::invalid_params(format!("Invalid params: {e}")))?;

        let provider = self.prompt_provider.read().await;
        let result = match provider.as_ref() {
            Some(p) => p
                .get(&get_params.name, get_params.arguments)
                .await
                .map_err(|e| JsonRpcError::invalid_params(e.to_string()))?,
            None => {
                return Err(JsonRpcError::invalid_params(format!(
                    "Prompt not found: {}",
                    get_params.name
                )));
            }
        };

        serde_json::to_value(result).map_err(|e| JsonRpcError::internal_error(e.to_string()))
    }

    async fn handle_set_log_level(&self, params: Option<Value>) -> Result<Value, JsonRpcError> {
        let level_params: SetLogLevelParams = params
            .ok_or_else(|| JsonRpcError::invalid_params("Missing params"))?
            .pipe(serde_json::from_value)
            .map_err(|e| JsonRpcError::invalid_params(format!("Invalid params: {e}")))?;

        *self.log_level.write().await = level_params.level;
        debug!(level = %level_params.level, "Log level changed");

        Ok(json!({}))
    }

    async fn handle_list_roots(&self) -> Result<Value, JsonRpcError> {
        // Default implementation returns empty roots
        Ok(json!({ "roots": [] }))
    }

    async fn handle_cancellation(&self, cancelled: CancelledNotification) {
        let request_id = cancelled.request_id.to_string();
        if let Some(sender) = self.pending_requests.write().await.remove(&request_id) {
            let _ = sender.send(());
            debug!(request_id = %request_id, "Request cancelled");
        }
    }

    // ========================================================================
    // Transport: Stdio
    // ========================================================================

    /// Run the server with stdio transport.
    pub async fn run_stdio(self: Arc<Self>) -> Result<()> {
        info!(server = %self.info.name, "Starting MCP server with stdio transport");
        self.running.store(true, Ordering::SeqCst);

        let stdin = tokio::io::stdin();
        let stdout = tokio::io::stdout();

        let mut reader = BufReader::new(stdin);
        let mut stdout = stdout;

        let mut line = String::new();

        while self.running.load(Ordering::SeqCst) {
            line.clear();
            match reader.read_line(&mut line).await {
                Ok(0) => {
                    // EOF
                    debug!("EOF received, shutting down");
                    break;
                }
                Ok(_) => {
                    let trimmed = line.trim();
                    if trimmed.is_empty() {
                        continue;
                    }

                    // Try to parse as request first
                    if let Ok(request) = serde_json::from_str::<JsonRpcRequest>(trimmed) {
                        let response = self.handle_request(request).await;
                        let response_json = serde_json::to_string(&response)
                            .context("Failed to serialize response")?;
                        stdout
                            .write_all(response_json.as_bytes())
                            .await
                            .context("Failed to write response")?;
                        stdout.write_all(b"\n").await?;
                        stdout.flush().await?;
                    }
                    // Try notification
                    else if let Ok(notification) =
                        serde_json::from_str::<JsonRpcNotification>(trimmed)
                    {
                        self.handle_notification(notification).await;
                    }
                    // Invalid message
                    else {
                        warn!(line = %trimmed, "Invalid JSON-RPC message");
                        let error_response = JsonRpcResponse::error(
                            RequestId::Number(0),
                            JsonRpcError::parse_error("Invalid JSON"),
                        );
                        let error_json = serde_json::to_string(&error_response)?;
                        stdout.write_all(error_json.as_bytes()).await?;
                        stdout.write_all(b"\n").await?;
                        stdout.flush().await?;
                    }
                }
                Err(e) => {
                    error!(error = %e, "Error reading from stdin");
                    break;
                }
            }
        }

        *self.state.write().await = ServerState::Stopped;
        self.running.store(false, Ordering::SeqCst);
        info!("MCP server stopped");

        Ok(())
    }

    /// Run the server with blocking stdio (for synchronous contexts).
    pub fn run_stdio_blocking(self: Arc<Self>) -> Result<()> {
        info!(server = %self.info.name, "Starting MCP server with blocking stdio transport");
        self.running.store(true, Ordering::SeqCst);

        let stdin = std::io::stdin();
        let stdout = std::io::stdout();

        let handle = stdin.lock();
        let mut stdout_handle = stdout.lock();

        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .context("Failed to create runtime")?;

        for line in handle.lines() {
            if !self.running.load(Ordering::SeqCst) {
                break;
            }

            let line = line.context("Failed to read line")?;
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }

            // Try to parse as request first
            if let Ok(request) = serde_json::from_str::<JsonRpcRequest>(trimmed) {
                let response = rt.block_on(self.handle_request(request));
                let response_json =
                    serde_json::to_string(&response).context("Failed to serialize response")?;
                writeln!(stdout_handle, "{response_json}").context("Failed to write response")?;
                stdout_handle.flush()?;
            }
            // Try notification
            else if let Ok(notification) = serde_json::from_str::<JsonRpcNotification>(trimmed) {
                rt.block_on(self.handle_notification(notification));
            }
            // Invalid message
            else {
                warn!(line = %trimmed, "Invalid JSON-RPC message");
                let error_response = JsonRpcResponse::error(
                    RequestId::Number(0),
                    JsonRpcError::parse_error("Invalid JSON"),
                );
                let error_json = serde_json::to_string(&error_response)?;
                writeln!(stdout_handle, "{error_json}")?;
                stdout_handle.flush()?;
            }
        }

        rt.block_on(async {
            *self.state.write().await = ServerState::Stopped;
        });
        self.running.store(false, Ordering::SeqCst);
        info!("MCP server stopped");

        Ok(())
    }

    // ========================================================================
    // Transport: HTTP
    // ========================================================================

    /// Run the server with HTTP transport on the given address.
    #[cfg(feature = "http")]
    pub async fn run_http(self: Arc<Self>, addr: std::net::SocketAddr) -> Result<()> {
        use axum::{Json, Router, extract::State, http::StatusCode, routing::post};

        info!(server = %self.info.name, addr = %addr, "Starting MCP server with HTTP transport");
        self.running.store(true, Ordering::SeqCst);

        async fn handle_json_rpc(
            State(server): State<Arc<McpServer>>,
            Json(request): Json<JsonRpcRequest>,
        ) -> (StatusCode, Json<JsonRpcResponse>) {
            let response = server.handle_request(request).await;
            (StatusCode::OK, Json(response))
        }

        let app = Router::new()
            .route("/", post(handle_json_rpc))
            .with_state(self.clone());

        let listener = tokio::net::TcpListener::bind(addr).await?;
        axum::serve(listener, app).await?;

        *self.state.write().await = ServerState::Stopped;
        self.running.store(false, Ordering::SeqCst);

        Ok(())
    }

    /// Stop the server.
    pub async fn stop(&self) {
        info!("Stopping MCP server");
        *self.state.write().await = ServerState::ShuttingDown;
        self.running.store(false, Ordering::SeqCst);
    }

    // ========================================================================
    // Notification Sending
    // ========================================================================

    /// Send a log message notification.
    pub fn create_log_notification(
        &self,
        level: LogLevel,
        message: impl Into<String>,
    ) -> JsonRpcNotification {
        let log_message = LogMessage::new(level, json!({ "message": message.into() }));
        JsonRpcNotification::new(methods::LOG_MESSAGE)
            .with_params(serde_json::to_value(log_message).unwrap_or(json!({})))
    }

    /// Create a tools list changed notification.
    pub fn create_tools_changed_notification(&self) -> JsonRpcNotification {
        JsonRpcNotification::new(methods::TOOLS_LIST_CHANGED)
    }

    /// Create a resources list changed notification.
    pub fn create_resources_changed_notification(&self) -> JsonRpcNotification {
        JsonRpcNotification::new(methods::RESOURCES_LIST_CHANGED)
    }

    /// Create a prompts list changed notification.
    pub fn create_prompts_changed_notification(&self) -> JsonRpcNotification {
        JsonRpcNotification::new(methods::PROMPTS_LIST_CHANGED)
    }
}

// Helper trait for pipe syntax
trait Pipe: Sized {
    fn pipe<F, R>(self, f: F) -> R
    where
        F: FnOnce(Self) -> R,
    {
        f(self)
    }
}

impl<T> Pipe for T {}

// ============================================================================
// Server Builder
// ============================================================================

/// Builder for creating MCP servers.
pub struct McpServerBuilder {
    name: String,
    version: String,
    capabilities: ServerCapabilities,
    tools: Vec<Arc<dyn ToolHandler>>,
    resource_provider: Option<Arc<dyn ResourceProvider>>,
    prompt_provider: Option<Arc<dyn PromptProvider>>,
    instructions: Option<String>,
}

impl McpServerBuilder {
    /// Create a new server builder.
    pub fn new(name: impl Into<String>, version: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            version: version.into(),
            capabilities: ServerCapabilities::default(),
            tools: Vec::new(),
            resource_provider: None,
            prompt_provider: None,
            instructions: None,
        }
    }

    /// Set server capabilities.
    pub fn capabilities(mut self, capabilities: ServerCapabilities) -> Self {
        self.capabilities = capabilities;
        self
    }

    /// Enable tools capability.
    pub fn with_tools_capability(mut self) -> Self {
        self.capabilities = self.capabilities.with_tools();
        self
    }

    /// Enable resources capability.
    pub fn with_resources_capability(mut self) -> Self {
        self.capabilities = self.capabilities.with_resources();
        self
    }

    /// Enable prompts capability.
    pub fn with_prompts_capability(mut self) -> Self {
        self.capabilities = self.capabilities.with_prompts();
        self
    }

    /// Enable logging capability.
    pub fn with_logging_capability(mut self) -> Self {
        self.capabilities = self.capabilities.with_logging();
        self
    }

    /// Add a tool definition (creates a no-op handler).
    pub fn tool(mut self, tool: Tool) -> Self {
        let handler = Arc::new(NoOpToolHandler { tool });
        self.tools.push(handler);
        self.capabilities = self.capabilities.with_tools();
        self
    }

    /// Add a tool handler.
    pub fn tool_handler(mut self, handler: Arc<dyn ToolHandler>) -> Self {
        self.tools.push(handler);
        self.capabilities = self.capabilities.with_tools();
        self
    }

    /// Add a tool with a synchronous handler function.
    pub fn tool_fn<F>(mut self, tool: Tool, handler: F) -> Self
    where
        F: Fn(Value) -> Result<CallToolResult> + Send + Sync + 'static,
    {
        let handler = Arc::new(FnToolHandler::new(tool, handler));
        self.tools.push(handler);
        self.capabilities = self.capabilities.with_tools();
        self
    }

    /// Set the resource provider.
    pub fn resource_provider(mut self, provider: Arc<dyn ResourceProvider>) -> Self {
        self.resource_provider = Some(provider);
        self.capabilities = self.capabilities.with_resources();
        self
    }

    /// Set the prompt provider.
    pub fn prompt_provider(mut self, provider: Arc<dyn PromptProvider>) -> Self {
        self.prompt_provider = Some(provider);
        self.capabilities = self.capabilities.with_prompts();
        self
    }

    /// Set instructions for clients.
    pub fn instructions(mut self, instructions: impl Into<String>) -> Self {
        self.instructions = Some(instructions.into());
        self
    }

    /// Build the server.
    pub fn build(self) -> Result<Arc<McpServer>> {
        let info = Implementation::new(&self.name, &self.version);
        let server = McpServer {
            info,
            capabilities: self.capabilities,
            tools: RwLock::new(HashMap::new()),
            resource_provider: RwLock::new(self.resource_provider),
            prompt_provider: RwLock::new(self.prompt_provider),
            log_level: RwLock::new(LogLevel::Info),
            state: RwLock::new(ServerState::Uninitialized),
            running: AtomicBool::new(false),
            request_id: AtomicU64::new(1),
            pending_requests: RwLock::new(HashMap::new()),
            client_info: RwLock::new(None),
            protocol_version: RwLock::new(None),
            instructions: self.instructions,
        };

        let server = Arc::new(server);

        // Register tools
        let tools = self.tools;
        let server_clone = server.clone();
        tokio::spawn(async move {
            for handler in tools {
                server_clone.register_tool(handler).await;
            }
        });

        Ok(server)
    }

    /// Build and run the server with stdio transport.
    pub async fn build_and_run_stdio(self) -> Result<()> {
        let server = self.build()?;
        server.run_stdio().await
    }
}

/// A no-op tool handler that returns an error.
struct NoOpToolHandler {
    tool: Tool,
}

#[async_trait::async_trait]
impl ToolHandler for NoOpToolHandler {
    fn tool(&self) -> Tool {
        self.tool.clone()
    }

    async fn execute(&self, _arguments: Value) -> Result<CallToolResult> {
        Ok(CallToolResult::error(format!(
            "Tool '{}' has no implementation",
            self.tool.name
        )))
    }
}

// ============================================================================
// Re-exports
// ============================================================================

pub use cortex_mcp_types;

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use cortex_mcp_types::{PropertySchema, ToolInputSchema};

    #[tokio::test]
    async fn test_server_creation() {
        let server = McpServerBuilder::new("test-server", "1.0.0")
            .with_tools_capability()
            .build()
            .unwrap();

        assert_eq!(server.info().name, "test-server");
        assert_eq!(server.info().version, "1.0.0");
        assert!(server.capabilities().tools.is_some());
    }

    #[tokio::test]
    async fn test_tool_registration() {
        let server = McpServerBuilder::new("test-server", "1.0.0")
            .build()
            .unwrap();

        let tool = Tool::new("test-tool", "A test tool");
        let handler = Arc::new(NoOpToolHandler { tool });

        server.register_tool(handler).await;

        let tools = server.tools().await;
        assert_eq!(tools.len(), 1);
        assert_eq!(tools[0].name, "test-tool");
    }

    #[tokio::test]
    async fn test_initialize_request() {
        let server = McpServerBuilder::new("test-server", "1.0.0")
            .with_tools_capability()
            .build()
            .unwrap();

        let request = JsonRpcRequest::new(1, methods::INITIALIZE)
            .with_params(serde_json::to_value(InitializeParams::default()).unwrap());

        let response = server.handle_request(request).await;
        assert!(response.is_success());

        let result: InitializeResult = serde_json::from_value(response.result.unwrap()).unwrap();
        assert_eq!(result.server_info.name, "test-server");
    }

    #[tokio::test]
    async fn test_list_tools_request() {
        let tool = Tool::new("echo", "Echo input")
            .with_schema(ToolInputSchema::object().property("message", PropertySchema::string()));

        let server = McpServerBuilder::new("test-server", "1.0.0")
            .tool(tool)
            .build()
            .unwrap();

        // Wait for tool registration
        tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;

        let request = JsonRpcRequest::new(1, methods::TOOLS_LIST);
        let response = server.handle_request(request).await;
        assert!(response.is_success());

        let result: ListToolsResult = serde_json::from_value(response.result.unwrap()).unwrap();
        assert_eq!(result.tools.len(), 1);
        assert_eq!(result.tools[0].name, "echo");
    }

    #[tokio::test]
    async fn test_call_tool_request() {
        let tool = Tool::new("echo", "Echo input");
        let server = McpServerBuilder::new("test-server", "1.0.0")
            .tool_fn(tool, |args| {
                let message = args
                    .get("message")
                    .and_then(|v| v.as_str())
                    .unwrap_or("no message");
                Ok(CallToolResult::text(message))
            })
            .build()
            .unwrap();

        // Wait for tool registration
        tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;

        let request = JsonRpcRequest::new(1, methods::TOOLS_CALL).with_params(json!({
            "name": "echo",
            "arguments": { "message": "Hello, World!" }
        }));

        let response = server.handle_request(request).await;
        assert!(response.is_success());

        let result: CallToolResult = serde_json::from_value(response.result.unwrap()).unwrap();
        assert!(!result.is_error());
        assert_eq!(result.content[0].as_text(), Some("Hello, World!"));
    }

    #[tokio::test]
    async fn test_unknown_method() {
        let server = McpServerBuilder::new("test-server", "1.0.0")
            .build()
            .unwrap();

        let request = JsonRpcRequest::new(1, "unknown/method");
        let response = server.handle_request(request).await;

        assert!(response.is_error());
        let error = response.error.unwrap();
        assert_eq!(error.code, cortex_mcp_types::ErrorCode::METHOD_NOT_FOUND);
    }

    #[tokio::test]
    async fn test_ping() {
        let server = McpServerBuilder::new("test-server", "1.0.0")
            .build()
            .unwrap();

        let request = JsonRpcRequest::new(1, methods::PING);
        let response = server.handle_request(request).await;

        assert!(response.is_success());
    }

    #[tokio::test]
    async fn test_set_log_level() {
        let server = McpServerBuilder::new("test-server", "1.0.0")
            .with_logging_capability()
            .build()
            .unwrap();

        assert_eq!(server.log_level().await, LogLevel::Info);

        let request = JsonRpcRequest::new(1, methods::LOGGING_SET_LEVEL)
            .with_params(json!({ "level": "debug" }));

        let response = server.handle_request(request).await;
        assert!(response.is_success());

        assert_eq!(server.log_level().await, LogLevel::Debug);
    }

    #[tokio::test]
    async fn test_static_resource_provider() {
        let mut provider = StaticResourceProvider::new();
        provider.add_text(
            Resource::new("file:///test.txt", "Test File"),
            "Hello, World!",
        );

        let resources = provider.list().await.unwrap();
        assert_eq!(resources.len(), 1);

        let content = provider.read("file:///test.txt").await.unwrap();
        assert_eq!(content.text, Some("Hello, World!".to_string()));
    }

    #[tokio::test]
    async fn test_server_state_transitions() {
        let server = McpServerBuilder::new("test-server", "1.0.0")
            .build()
            .unwrap();

        assert_eq!(server.state().await, ServerState::Uninitialized);

        // Initialize
        let request = JsonRpcRequest::new(1, methods::INITIALIZE)
            .with_params(serde_json::to_value(InitializeParams::default()).unwrap());
        server.handle_request(request).await;

        assert_eq!(server.state().await, ServerState::Initializing);

        // Send initialized notification
        let notification = JsonRpcNotification::new(methods::INITIALIZED);
        server.handle_notification(notification).await;

        assert_eq!(server.state().await, ServerState::Ready);

        // Stop
        server.stop().await;
        assert_eq!(server.state().await, ServerState::ShuttingDown);
    }

    #[test]
    fn test_request_id_generation() {
        let server = McpServer::new(
            Implementation::new("test", "1.0.0"),
            ServerCapabilities::default(),
        );

        let id1 = server.next_request_id();
        let id2 = server.next_request_id();
        let id3 = server.next_request_id();

        assert!(matches!(id1, RequestId::Number(1)));
        assert!(matches!(id2, RequestId::Number(2)));
        assert!(matches!(id3, RequestId::Number(3)));
    }
}
