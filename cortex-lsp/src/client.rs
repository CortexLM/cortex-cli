//! LSP client implementation.

use crate::{Diagnostic, DiagnosticSeverity, LspError, LspServerConfig, Result};
use lsp_types::request::{GotoImplementationParams, GotoImplementationResponse};
use lsp_types::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::{mpsc, Mutex, RwLock};
use tracing::{debug, error, info, warn};

/// Default timeout for LSP requests in seconds.
const DEFAULT_REQUEST_TIMEOUT_SECS: u64 = 30;

/// Default timeout for reading individual headers/content in seconds.
const DEFAULT_READ_TIMEOUT_SECS: u64 = 60;

/// Maximum allowed content length to prevent memory exhaustion (10MB).
const MAX_CONTENT_LENGTH: usize = 10 * 1024 * 1024;

/// Configuration for LSP client timeouts.
#[derive(Debug, Clone)]
pub struct LspClientConfig {
    /// Timeout for LSP requests (default: 30 seconds).
    pub request_timeout: Duration,
    /// Timeout for reading responses (default: 60 seconds).
    pub read_timeout: Duration,
    /// Maximum content length for responses (default: 10MB).
    pub max_content_length: usize,
}

impl Default for LspClientConfig {
    fn default() -> Self {
        Self {
            request_timeout: Duration::from_secs(DEFAULT_REQUEST_TIMEOUT_SECS),
            read_timeout: Duration::from_secs(DEFAULT_READ_TIMEOUT_SECS),
            max_content_length: MAX_CONTENT_LENGTH,
        }
    }
}

impl LspClientConfig {
    /// Create a new configuration with custom request timeout.
    pub fn with_request_timeout(mut self, timeout: Duration) -> Self {
        self.request_timeout = timeout;
        self
    }

    /// Create a new configuration with custom read timeout.
    pub fn with_read_timeout(mut self, timeout: Duration) -> Self {
        self.read_timeout = timeout;
        self
    }

    /// Create a new configuration with custom max content length.
    pub fn with_max_content_length(mut self, max_length: usize) -> Self {
        self.max_content_length = max_length;
        self
    }
}

/// Server capabilities cached from initialization.
#[derive(Debug, Clone, Default)]
pub struct CachedServerCapabilities {
    /// Whether the server supports hover.
    pub hover: bool,
    /// Whether the server supports goto definition.
    pub goto_definition: bool,
    /// Whether the server supports find references.
    pub find_references: bool,
    /// Whether the server supports document symbols.
    pub document_symbol: bool,
    /// Whether the server supports workspace symbols.
    pub workspace_symbol: bool,
    /// Whether the server supports completion.
    pub completion: bool,
    /// Whether the server supports signature help.
    pub signature_help: bool,
    /// Whether the server supports rename.
    pub rename: bool,
    /// Whether the server supports formatting.
    pub formatting: bool,
    /// Whether the server supports goto implementation.
    pub implementation: bool,
    /// Whether the server supports call hierarchy.
    pub call_hierarchy: bool,
    /// Whether the server supports code actions.
    pub code_action: bool,
}

impl CachedServerCapabilities {
    /// Parse capabilities from InitializeResult.
    fn from_initialize_result(result: &InitializeResult) -> Self {
        let caps = &result.capabilities;
        Self {
            hover: caps.hover_provider.is_some(),
            goto_definition: caps.definition_provider.is_some(),
            find_references: caps.references_provider.is_some(),
            document_symbol: caps.document_symbol_provider.is_some(),
            workspace_symbol: caps.workspace_symbol_provider.is_some(),
            completion: caps.completion_provider.is_some(),
            signature_help: caps.signature_help_provider.is_some(),
            rename: caps.rename_provider.is_some(),
            formatting: caps.document_formatting_provider.is_some(),
            implementation: caps.implementation_provider.is_some(),
            call_hierarchy: caps.call_hierarchy_provider.is_some(),
            code_action: caps.code_action_provider.is_some(),
        }
    }
}

/// LSP client for communicating with a language server.
pub struct LspClient {
    config: LspServerConfig,
    client_config: LspClientConfig,
    process: Mutex<Option<Child>>,
    stdin: Mutex<Option<tokio::process::ChildStdin>>,
    request_id: AtomicU64,
    pending_requests: Arc<RwLock<HashMap<u64, mpsc::Sender<Value>>>>,
    root_uri: Option<Url>,
    initialized: RwLock<bool>,
    diagnostics: Arc<RwLock<HashMap<PathBuf, Vec<Diagnostic>>>>,
    /// Flag indicating if the server process has crashed or stopped.
    server_alive: Arc<AtomicBool>,
    /// Cached server capabilities.
    capabilities: RwLock<Option<CachedServerCapabilities>>,
    /// Shutdown signal sender for the response reader task.
    shutdown_tx: Mutex<Option<mpsc::Sender<()>>>,
}

impl LspClient {
    /// Create a new LSP client with default configuration.
    pub fn new(config: LspServerConfig) -> Self {
        Self::with_client_config(config, LspClientConfig::default())
    }

    /// Create a new LSP client with custom client configuration.
    pub fn with_client_config(config: LspServerConfig, client_config: LspClientConfig) -> Self {
        Self {
            config,
            client_config,
            process: Mutex::new(None),
            stdin: Mutex::new(None),
            request_id: AtomicU64::new(1),
            pending_requests: Arc::new(RwLock::new(HashMap::new())),
            root_uri: None,
            initialized: RwLock::new(false),
            diagnostics: Arc::new(RwLock::new(HashMap::new())),
            server_alive: Arc::new(AtomicBool::new(false)),
            capabilities: RwLock::new(None),
            shutdown_tx: Mutex::new(None),
        }
    }

    /// Set the workspace root for this client.
    pub fn with_root(mut self, root: &Path) -> Self {
        self.root_uri = Url::from_file_path(root).ok();
        self
    }

    /// Check if the server process is still alive.
    pub fn is_server_alive(&self) -> bool {
        self.server_alive.load(Ordering::SeqCst)
    }

    /// Get the cached server capabilities.
    pub async fn get_capabilities(&self) -> Option<CachedServerCapabilities> {
        self.capabilities.read().await.clone()
    }

    /// Check if the server supports a specific capability.
    async fn check_capability(&self, capability_name: &str) -> Result<()> {
        let caps = self.capabilities.read().await;
        if let Some(ref caps) = *caps {
            let supported = match capability_name {
                "hover" => caps.hover,
                "definition" => caps.goto_definition,
                "references" => caps.find_references,
                "documentSymbol" => caps.document_symbol,
                "workspaceSymbol" => caps.workspace_symbol,
                "completion" => caps.completion,
                "signatureHelp" => caps.signature_help,
                "rename" => caps.rename,
                "formatting" => caps.formatting,
                "implementation" => caps.implementation,
                "callHierarchy" => caps.call_hierarchy,
                "codeAction" => caps.code_action,
                _ => true, // Unknown capabilities are assumed supported
            };
            if !supported {
                return Err(LspError::Communication(format!(
                    "Server does not support '{}' capability",
                    capability_name
                )));
            }
        }
        Ok(())
    }

    /// Ensure the server is alive before making requests.
    fn ensure_server_alive(&self) -> Result<()> {
        if !self.server_alive.load(Ordering::SeqCst) {
            return Err(LspError::Communication(
                "LSP server has crashed or is not running".into(),
            ));
        }
        Ok(())
    }

    /// Start the LSP server process.
    pub async fn start(&self) -> Result<()> {
        if self.config.command.is_empty() {
            return Err(LspError::StartFailed("No command specified".into()));
        }

        let mut cmd = Command::new(&self.config.command[0]);
        if self.config.command.len() > 1 {
            cmd.args(&self.config.command[1..]);
        }

        for (key, value) in &self.config.env {
            cmd.env(key, value);
        }

        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let mut child = cmd.spawn().map_err(|e| {
            LspError::StartFailed(format!("Failed to spawn {}: {}", self.config.command[0], e))
        })?;

        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| LspError::StartFailed("Failed to get stdin".into()))?;

        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| LspError::StartFailed("Failed to get stdout".into()))?;

        *self.stdin.lock().await = Some(stdin);

        // Mark server as alive
        self.server_alive.store(true, Ordering::SeqCst);

        // Create shutdown channel for the response reader
        let (shutdown_tx, shutdown_rx) = mpsc::channel(1);
        *self.shutdown_tx.lock().await = Some(shutdown_tx);

        // Start reading responses in background
        let pending = self.pending_requests.clone();
        let diagnostics = self.diagnostics.clone();
        let server_alive = self.server_alive.clone();
        let read_timeout = self.client_config.read_timeout;
        let max_content_length = self.client_config.max_content_length;

        tokio::spawn(async move {
            Self::read_responses(
                stdout,
                pending,
                diagnostics,
                server_alive.clone(),
                shutdown_rx,
                read_timeout,
                max_content_length,
            )
            .await;
            // Mark server as dead when response reader exits
            server_alive.store(false, Ordering::SeqCst);
        });

        // Store the process
        *self.process.lock().await = Some(child);

        // Start process monitor to detect crashes (Unix only)
        #[cfg(unix)]
        {
            let server_alive_monitor = self.server_alive.clone();
            let server_name = self.config.name.clone();
            let pending_for_cleanup = self.pending_requests.clone();

            // Get the process handle for monitoring
            let process_guard = self.process.lock().await;
            if let Some(ref child) = *process_guard {
                let child_id = child.id();
                drop(process_guard); // Release the lock before spawning

                tokio::spawn(async move {
                    // Monitor process by periodically checking if it's still running
                    loop {
                        tokio::time::sleep(Duration::from_secs(5)).await;

                        if !server_alive_monitor.load(Ordering::SeqCst) {
                            break;
                        }

                        // Check if process exists using kill -0
                        use std::process::Command as StdCommand;
                        let exists = StdCommand::new("kill")
                            .args(["-0", &child_id.unwrap_or(0).to_string()])
                            .output()
                            .map(|o| o.status.success())
                            .unwrap_or(false);

                        if !exists && server_alive_monitor.load(Ordering::SeqCst) {
                            warn!("LSP server '{}' process has died unexpectedly", server_name);
                            server_alive_monitor.store(false, Ordering::SeqCst);

                            // Clean up pending requests
                            let mut pending = pending_for_cleanup.write().await;
                            pending.clear();
                            break;
                        }
                    }
                });
            } else {
                drop(process_guard);
            }
        }

        // On Windows, we rely on the response reader detecting EOF
        #[cfg(windows)]
        {
            // No additional process monitoring needed - the response reader task
            // will detect EOF when the process exits and set server_alive to false
        }

        info!("Started LSP server: {}", self.config.name);
        Ok(())
    }

    /// Initialize the LSP server.
    #[allow(deprecated)] // root_uri is deprecated but still widely used
    pub async fn initialize(&self) -> Result<()> {
        let params = InitializeParams {
            process_id: Some(std::process::id()),
            root_uri: self.root_uri.clone(),
            capabilities: ClientCapabilities {
                text_document: Some(TextDocumentClientCapabilities {
                    synchronization: Some(TextDocumentSyncClientCapabilities {
                        dynamic_registration: Some(false),
                        will_save: Some(false),
                        will_save_wait_until: Some(false),
                        did_save: Some(true),
                    }),
                    completion: Some(CompletionClientCapabilities {
                        dynamic_registration: Some(false),
                        completion_item: Some(CompletionItemCapability {
                            snippet_support: Some(true),
                            ..Default::default()
                        }),
                        ..Default::default()
                    }),
                    hover: Some(HoverClientCapabilities {
                        dynamic_registration: Some(false),
                        content_format: Some(vec![MarkupKind::Markdown, MarkupKind::PlainText]),
                    }),
                    publish_diagnostics: Some(PublishDiagnosticsClientCapabilities {
                        related_information: Some(true),
                        ..Default::default()
                    }),
                    implementation: Some(GotoCapability {
                        dynamic_registration: Some(false),
                        link_support: Some(true),
                    }),
                    call_hierarchy: Some(CallHierarchyClientCapabilities {
                        dynamic_registration: Some(false),
                    }),
                    ..Default::default()
                }),
                ..Default::default()
            },
            initialization_options: if self.config.init_options.is_null() {
                None
            } else {
                Some(self.config.init_options.clone())
            },
            ..Default::default()
        };

        let result: InitializeResult = self.request("initialize", params).await?;

        // Cache server capabilities
        let cached_caps = CachedServerCapabilities::from_initialize_result(&result);
        *self.capabilities.write().await = Some(cached_caps);

        // Send initialized notification
        self.notify("initialized", InitializedParams {}).await?;

        *self.initialized.write().await = true;
        info!("LSP server initialized: {}", self.config.name);
        Ok(())
    }

    /// Send a request to the LSP server.
    pub async fn request<P: Serialize, R: for<'de> Deserialize<'de>>(
        &self,
        method: &str,
        params: P,
    ) -> Result<R> {
        // Ensure server is alive before making request
        self.ensure_server_alive()?;

        let id = self.request_id.fetch_add(1, Ordering::SeqCst);

        let request = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params
        });

        let (tx, mut rx) = mpsc::channel(1);
        self.pending_requests.write().await.insert(id, tx);

        // Send message with error handling
        if let Err(e) = self.send_message(&request).await {
            // Clean up the pending request on send failure
            self.pending_requests.write().await.remove(&id);
            return Err(e);
        }

        // Wait for response with configurable timeout
        let timeout_result =
            tokio::time::timeout(self.client_config.request_timeout, rx.recv()).await;

        // Clean up the pending request regardless of outcome
        self.pending_requests.write().await.remove(&id);

        let response = match timeout_result {
            Ok(Some(response)) => response,
            Ok(None) => {
                // Channel was closed, server likely crashed
                return Err(LspError::Communication(
                    "Response channel closed unexpectedly".into(),
                ));
            }
            Err(_) => {
                // Timeout occurred
                warn!(
                    "LSP request '{}' (id={}) timed out after {:?}",
                    method, id, self.client_config.request_timeout
                );
                return Err(LspError::Timeout);
            }
        };

        if let Some(error) = response.get("error") {
            return Err(LspError::Communication(error.to_string()));
        }

        let result = response
            .get("result")
            .ok_or_else(|| LspError::Communication("No result in response".into()))?;

        serde_json::from_value(result.clone()).map_err(|e| e.into())
    }

    /// Send a notification to the LSP server.
    pub async fn notify<P: Serialize>(&self, method: &str, params: P) -> Result<()> {
        let notification = json!({
            "jsonrpc": "2.0",
            "method": method,
            "params": params
        });

        self.send_message(&notification).await
    }

    /// Open a document.
    pub async fn did_open(&self, path: &Path, language_id: &str, text: &str) -> Result<()> {
        let uri = Url::from_file_path(path)
            .map_err(|_| LspError::Communication("Invalid path".into()))?;

        let params = DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri,
                language_id: language_id.to_string(),
                version: 1,
                text: text.to_string(),
            },
        };

        self.notify("textDocument/didOpen", params).await
    }

    /// Close a document.
    pub async fn did_close(&self, path: &Path) -> Result<()> {
        let uri = Url::from_file_path(path)
            .map_err(|_| LspError::Communication("Invalid path".into()))?;

        let params = DidCloseTextDocumentParams {
            text_document: TextDocumentIdentifier { uri },
        };

        self.notify("textDocument/didClose", params).await
    }

    /// Get hover information.
    pub async fn hover(&self, path: &Path, line: u32, character: u32) -> Result<Option<Hover>> {
        self.check_capability("hover").await?;

        let uri = Url::from_file_path(path)
            .map_err(|_| LspError::Communication("Invalid path".into()))?;

        let params = HoverParams {
            text_document_position_params: TextDocumentPositionParams {
                text_document: TextDocumentIdentifier { uri },
                position: Position { line, character },
            },
            work_done_progress_params: Default::default(),
        };

        self.request("textDocument/hover", params).await
    }

    /// Go to definition.
    pub async fn goto_definition(
        &self,
        path: &Path,
        line: u32,
        character: u32,
    ) -> Result<Option<GotoDefinitionResponse>> {
        self.check_capability("definition").await?;

        let uri = Url::from_file_path(path)
            .map_err(|_| LspError::Communication("Invalid path".into()))?;

        let params = GotoDefinitionParams {
            text_document_position_params: TextDocumentPositionParams {
                text_document: TextDocumentIdentifier { uri },
                position: Position { line, character },
            },
            work_done_progress_params: Default::default(),
            partial_result_params: Default::default(),
        };

        self.request("textDocument/definition", params).await
    }

    /// Find all references to a symbol.
    pub async fn find_references(
        &self,
        path: &Path,
        line: u32,
        character: u32,
        include_declaration: bool,
    ) -> Result<Option<Vec<Location>>> {
        self.check_capability("references").await?;

        let uri = Url::from_file_path(path)
            .map_err(|_| LspError::Communication("Invalid path".into()))?;

        let params = ReferenceParams {
            text_document_position: TextDocumentPositionParams {
                text_document: TextDocumentIdentifier { uri },
                position: Position { line, character },
            },
            context: ReferenceContext {
                include_declaration,
            },
            work_done_progress_params: Default::default(),
            partial_result_params: Default::default(),
        };

        self.request("textDocument/references", params).await
    }

    /// Get document symbols (functions, classes, variables, etc.).
    pub async fn document_symbols(&self, path: &Path) -> Result<Option<DocumentSymbolResponse>> {
        self.check_capability("documentSymbol").await?;

        let uri = Url::from_file_path(path)
            .map_err(|_| LspError::Communication("Invalid path".into()))?;

        let params = DocumentSymbolParams {
            text_document: TextDocumentIdentifier { uri },
            work_done_progress_params: Default::default(),
            partial_result_params: Default::default(),
        };

        self.request("textDocument/documentSymbol", params).await
    }

    /// Search for symbols across the workspace.
    pub async fn workspace_symbols(&self, query: &str) -> Result<Option<Vec<SymbolInformation>>> {
        self.check_capability("workspaceSymbol").await?;

        let params = WorkspaceSymbolParams {
            query: query.to_string(),
            work_done_progress_params: Default::default(),
            partial_result_params: Default::default(),
        };

        self.request("workspace/symbol", params).await
    }

    /// Get completion items at a position.
    pub async fn completion(
        &self,
        path: &Path,
        line: u32,
        character: u32,
    ) -> Result<Option<CompletionResponse>> {
        self.check_capability("completion").await?;

        let uri = Url::from_file_path(path)
            .map_err(|_| LspError::Communication("Invalid path".into()))?;

        let params = CompletionParams {
            text_document_position: TextDocumentPositionParams {
                text_document: TextDocumentIdentifier { uri },
                position: Position { line, character },
            },
            work_done_progress_params: Default::default(),
            partial_result_params: Default::default(),
            context: None,
        };

        self.request("textDocument/completion", params).await
    }

    /// Get signature help at a position.
    pub async fn signature_help(
        &self,
        path: &Path,
        line: u32,
        character: u32,
    ) -> Result<Option<SignatureHelp>> {
        self.check_capability("signatureHelp").await?;

        let uri = Url::from_file_path(path)
            .map_err(|_| LspError::Communication("Invalid path".into()))?;

        let params = SignatureHelpParams {
            text_document_position_params: TextDocumentPositionParams {
                text_document: TextDocumentIdentifier { uri },
                position: Position { line, character },
            },
            work_done_progress_params: Default::default(),
            context: None,
        };

        self.request("textDocument/signatureHelp", params).await
    }

    /// Rename a symbol across the workspace.
    pub async fn rename(
        &self,
        path: &Path,
        line: u32,
        character: u32,
        new_name: &str,
    ) -> Result<Option<WorkspaceEdit>> {
        self.check_capability("rename").await?;

        let uri = Url::from_file_path(path)
            .map_err(|_| LspError::Communication("Invalid path".into()))?;

        let params = RenameParams {
            text_document_position: TextDocumentPositionParams {
                text_document: TextDocumentIdentifier { uri },
                position: Position { line, character },
            },
            new_name: new_name.to_string(),
            work_done_progress_params: Default::default(),
        };

        self.request("textDocument/rename", params).await
    }

    /// Format a document.
    pub async fn format(&self, path: &Path) -> Result<Option<Vec<TextEdit>>> {
        self.check_capability("formatting").await?;

        let uri = Url::from_file_path(path)
            .map_err(|_| LspError::Communication("Invalid path".into()))?;

        let params = DocumentFormattingParams {
            text_document: TextDocumentIdentifier { uri },
            options: FormattingOptions {
                tab_size: 4,
                insert_spaces: true,
                ..Default::default()
            },
            work_done_progress_params: Default::default(),
        };

        self.request("textDocument/formatting", params).await
    }

    /// Go to implementation (find implementations of interface/trait).
    pub async fn goto_implementation(
        &self,
        path: &Path,
        line: u32,
        character: u32,
    ) -> Result<Option<GotoImplementationResponse>> {
        self.check_capability("implementation").await?;

        let uri = Url::from_file_path(path)
            .map_err(|_| LspError::Communication("Invalid path".into()))?;

        let params = GotoImplementationParams {
            text_document_position_params: TextDocumentPositionParams {
                text_document: TextDocumentIdentifier { uri },
                position: Position { line, character },
            },
            work_done_progress_params: Default::default(),
            partial_result_params: Default::default(),
        };

        self.request("textDocument/implementation", params).await
    }

    /// Prepare call hierarchy at a position.
    /// Returns call hierarchy items that can be used with incoming/outgoing calls.
    pub async fn prepare_call_hierarchy(
        &self,
        path: &Path,
        line: u32,
        character: u32,
    ) -> Result<Option<Vec<CallHierarchyItem>>> {
        self.check_capability("callHierarchy").await?;

        let uri = Url::from_file_path(path)
            .map_err(|_| LspError::Communication("Invalid path".into()))?;

        let params = CallHierarchyPrepareParams {
            text_document_position_params: TextDocumentPositionParams {
                text_document: TextDocumentIdentifier { uri },
                position: Position { line, character },
            },
            work_done_progress_params: Default::default(),
        };

        self.request("textDocument/prepareCallHierarchy", params)
            .await
    }

    /// Get incoming calls (find all callers of a function).
    pub async fn incoming_calls(
        &self,
        item: &CallHierarchyItem,
    ) -> Result<Option<Vec<CallHierarchyIncomingCall>>> {
        let params = CallHierarchyIncomingCallsParams {
            item: item.clone(),
            work_done_progress_params: Default::default(),
            partial_result_params: Default::default(),
        };

        self.request("callHierarchy/incomingCalls", params).await
    }

    /// Get outgoing calls (find all functions called by this function).
    pub async fn outgoing_calls(
        &self,
        item: &CallHierarchyItem,
    ) -> Result<Option<Vec<CallHierarchyOutgoingCall>>> {
        let params = CallHierarchyOutgoingCallsParams {
            item: item.clone(),
            work_done_progress_params: Default::default(),
            partial_result_params: Default::default(),
        };

        self.request("callHierarchy/outgoingCalls", params).await
    }

    /// Get code actions (quick fixes, refactorings) for a range.
    pub async fn code_actions(
        &self,
        path: &Path,
        start_line: u32,
        start_char: u32,
        end_line: u32,
        end_char: u32,
    ) -> Result<Option<CodeActionResponse>> {
        self.check_capability("codeAction").await?;

        let uri = Url::from_file_path(path)
            .map_err(|_| LspError::Communication("Invalid path".into()))?;

        let params = CodeActionParams {
            text_document: TextDocumentIdentifier { uri },
            range: Range {
                start: Position {
                    line: start_line,
                    character: start_char,
                },
                end: Position {
                    line: end_line,
                    character: end_char,
                },
            },
            context: CodeActionContext {
                diagnostics: Vec::new(),
                only: None,
                trigger_kind: None,
            },
            work_done_progress_params: Default::default(),
            partial_result_params: Default::default(),
        };

        self.request("textDocument/codeAction", params).await
    }

    /// Get diagnostics for a file.
    pub async fn get_diagnostics(&self, path: &Path) -> Vec<Diagnostic> {
        self.diagnostics
            .read()
            .await
            .get(path)
            .cloned()
            .unwrap_or_default()
    }

    /// Get all diagnostics.
    pub async fn all_diagnostics(&self) -> HashMap<PathBuf, Vec<Diagnostic>> {
        self.diagnostics.read().await.clone()
    }

    /// Shutdown the LSP server.
    pub async fn shutdown(&self) -> Result<()> {
        // Signal the response reader to stop
        if let Some(tx) = self.shutdown_tx.lock().await.take() {
            let _ = tx.send(()).await;
        }

        // Mark server as not alive
        self.server_alive.store(false, Ordering::SeqCst);

        // Try to send shutdown request if server is still responsive
        let shutdown_result = tokio::time::timeout(
            Duration::from_secs(5),
            self.request::<Value, Value>("shutdown", Value::Null),
        )
        .await;

        match shutdown_result {
            Ok(Ok(_)) => {
                // Server acknowledged shutdown, send exit notification
                let _ = self.notify("exit", Value::Null).await;
            }
            Ok(Err(e)) => {
                warn!("Shutdown request failed: {}", e);
            }
            Err(_) => {
                warn!("Shutdown request timed out");
            }
        }

        // Kill the process if it's still running
        if let Some(mut process) = self.process.lock().await.take() {
            let _ = process.kill().await;
        }

        // Clean up pending requests
        let mut pending = self.pending_requests.write().await;
        pending.clear();

        info!("LSP server shutdown: {}", self.config.name);
        Ok(())
    }

    async fn send_message(&self, message: &Value) -> Result<()> {
        let content = serde_json::to_string(message)?;
        let header = format!("Content-Length: {}\r\n\r\n", content.len());

        let mut stdin = self.stdin.lock().await;
        if let Some(stdin) = stdin.as_mut() {
            stdin.write_all(header.as_bytes()).await?;
            stdin.write_all(content.as_bytes()).await?;
            stdin.flush().await?;
            debug!(
                "Sent LSP message: {}",
                message.get("method").unwrap_or(&serde_json::Value::Null)
            );
            Ok(())
        } else {
            Err(LspError::Communication("Server not started".into()))
        }
    }

    async fn read_responses(
        stdout: tokio::process::ChildStdout,
        pending: Arc<RwLock<HashMap<u64, mpsc::Sender<Value>>>>,
        diagnostics: Arc<RwLock<HashMap<PathBuf, Vec<Diagnostic>>>>,
        server_alive: Arc<AtomicBool>,
        mut shutdown_rx: mpsc::Receiver<()>,
        read_timeout: Duration,
        max_content_length: usize,
    ) {
        let mut reader = BufReader::new(stdout);

        loop {
            // Check for shutdown signal
            tokio::select! {
                _ = shutdown_rx.recv() => {
                    debug!("Response reader received shutdown signal");
                    break;
                }
                result = Self::read_single_message(&mut reader, read_timeout, max_content_length) => {
                    match result {
                        Ok(Some(message)) => {
                            // Handle response
                            if let Some(id) = message.get("id").and_then(|i| i.as_u64()) {
                                let tx = pending.write().await.remove(&id);
                                if let Some(tx) = tx {
                                    if tx.send(message).await.is_err() {
                                        debug!("Failed to send response for request {}: receiver dropped", id);
                                    }
                                }
                            }
                            // Handle notification
                            else if let Some(method) = message.get("method").and_then(|m| m.as_str()) {
                                if method == "textDocument/publishDiagnostics" {
                                    if let Some(params) = message.get("params") {
                                        Self::handle_diagnostics(params, &diagnostics).await;
                                    }
                                }
                            }
                        }
                        Ok(None) => {
                            // EOF - server closed stdout
                            debug!("LSP server closed stdout (EOF)");
                            break;
                        }
                        Err(e) => {
                            error!("Error reading LSP response: {}", e);
                            // Continue trying to read unless it's a fatal error
                            if e.contains("timeout") {
                                // Timeout reading - may indicate a malformed message or stuck server
                                warn!("Timeout reading LSP message, continuing...");
                                continue;
                            }
                            // For other errors, break the loop
                            break;
                        }
                    }
                }
            }
        }

        // Mark server as not alive when we exit
        server_alive.store(false, Ordering::SeqCst);

        // Clean up any remaining pending requests
        let mut pending_guard = pending.write().await;
        if !pending_guard.is_empty() {
            warn!(
                "Cleaning up {} pending requests due to response reader exit",
                pending_guard.len()
            );
            pending_guard.clear();
        }
    }

    /// Read a single LSP message from the reader with timeout.
    async fn read_single_message(
        reader: &mut BufReader<tokio::process::ChildStdout>,
        read_timeout: Duration,
        max_content_length: usize,
    ) -> std::result::Result<Option<Value>, String> {
        // Read headers with timeout
        let mut content_length: usize = 0;

        loop {
            let mut line = String::new();
            let read_result = tokio::time::timeout(read_timeout, reader.read_line(&mut line)).await;

            match read_result {
                Ok(Ok(0)) => {
                    // EOF
                    return Ok(None);
                }
                Ok(Ok(_)) => {
                    if line == "\r\n" || line == "\n" {
                        // End of headers
                        break;
                    }

                    if let Some(len_str) = line.strip_prefix("Content-Length: ") {
                        content_length = len_str
                            .trim()
                            .parse()
                            .map_err(|e| format!("Invalid Content-Length: {}", e))?;

                        // Validate content length to prevent memory exhaustion
                        if content_length > max_content_length {
                            return Err(format!(
                                "Content-Length {} exceeds maximum allowed {}",
                                content_length, max_content_length
                            ));
                        }
                    }
                }
                Ok(Err(e)) => {
                    return Err(format!("IO error reading headers: {}", e));
                }
                Err(_) => {
                    return Err("timeout reading headers".to_string());
                }
            }
        }

        if content_length == 0 {
            // Invalid message format, skip
            return Err("Invalid message: no Content-Length header".to_string());
        }

        // Read content with timeout
        let mut content = vec![0u8; content_length];
        let read_result = tokio::time::timeout(read_timeout, reader.read_exact(&mut content)).await;

        match read_result {
            Ok(Ok(_bytes_read)) => {
                // Parse JSON
                serde_json::from_slice(&content)
                    .map(Some)
                    .map_err(|e| format!("JSON parse error: {}", e))
            }
            Ok(Err(e)) => Err(format!("IO error reading content: {}", e)),
            Err(_) => Err("timeout reading content".to_string()),
        }
    }

    async fn handle_diagnostics(
        params: &Value,
        diagnostics: &RwLock<HashMap<PathBuf, Vec<Diagnostic>>>,
    ) {
        let uri = params.get("uri").and_then(|u| u.as_str());
        let diags = params.get("diagnostics").and_then(|d| d.as_array());

        if let (Some(uri), Some(diags)) = (uri, diags) {
            if let Ok(url) = Url::parse(uri) {
                if let Ok(path) = url.to_file_path() {
                    let converted: Vec<Diagnostic> = diags
                        .iter()
                        .filter_map(|d| {
                            let range = d.get("range")?;
                            let start = range.get("start")?;
                            let line = start.get("line")?.as_u64()? as u32 + 1;
                            let column = start.get("character")?.as_u64()? as u32 + 1;
                            let message = d.get("message")?.as_str()?.to_string();
                            let severity = d
                                .get("severity")
                                .and_then(|s| s.as_u64())
                                .map(|s| match s {
                                    1 => DiagnosticSeverity::Error,
                                    2 => DiagnosticSeverity::Warning,
                                    3 => DiagnosticSeverity::Information,
                                    _ => DiagnosticSeverity::Hint,
                                })
                                .unwrap_or(DiagnosticSeverity::Error);

                            let mut diag = Diagnostic::new(path.clone(), line, column, message)
                                .with_severity(severity);

                            if let Some(source) = d.get("source").and_then(|s| s.as_str()) {
                                diag = diag.with_source(source);
                            }

                            if let Some(code) = d.get("code") {
                                let code_str = if code.is_string() {
                                    code.as_str().map(String::from)
                                } else if code.is_number() {
                                    Some(code.to_string())
                                } else {
                                    None
                                };
                                if let Some(c) = code_str {
                                    diag = diag.with_code(c);
                                }
                            }

                            Some(diag)
                        })
                        .collect();

                    diagnostics.write().await.insert(path, converted);
                }
            }
        }
    }
}

impl Drop for LspClient {
    fn drop(&mut self) {
        // Process will be killed when dropped
    }
}
