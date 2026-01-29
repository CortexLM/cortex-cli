//! Tauri commands for LSP management
//!
//! This module provides the Tauri command handlers for starting/stopping
//! language servers and making LSP requests from the frontend.
//!
//! Supports multi-provider LSP (like VS Code) where multiple language servers
//! can handle the same language, with results merged from all providers.

use std::collections::HashMap;
use std::collections::HashSet;
use std::sync::Arc;

use chrono::Local;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::mpsc;
use tracing::{error, info, warn};

use super::client::LspClient;
use super::types::*;

/// Maximum number of log entries to keep per server
const MAX_LOG_ENTRIES: usize = 1000;

/// State for managing LSP clients with multi-provider support
pub struct LspState {
    /// Map: server_id -> LspClient
    clients: Mutex<HashMap<String, Arc<LspClient>>>,
    /// Map: language_id -> Vec<server_id> (for multi-provider support)
    language_clients: Mutex<HashMap<String, Vec<String>>>,
    /// Map: server_id -> Vec<log_entry> (for storing server logs)
    server_logs: Mutex<HashMap<String, Vec<String>>>,
    diagnostics_tx: mpsc::UnboundedSender<DiagnosticsEvent>,
    diagnostics_rx: Mutex<Option<mpsc::UnboundedReceiver<DiagnosticsEvent>>>,
}

impl LspState {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::unbounded_channel();
        Self {
            clients: Mutex::new(HashMap::new()),
            language_clients: Mutex::new(HashMap::new()),
            server_logs: Mutex::new(HashMap::new()),
            diagnostics_tx: tx,
            diagnostics_rx: Mutex::new(Some(rx)),
        }
    }

    /// Add a log entry for a server
    pub fn add_log(&self, server_id: &str, message: String) {
        let mut logs = self.server_logs.lock();
        let entries = logs.entry(server_id.to_string()).or_insert_with(Vec::new);
        entries.push(format!("[{}] {}", Local::now().format("%H:%M:%S"), message));
        // Keep only the last MAX_LOG_ENTRIES
        if entries.len() > MAX_LOG_ENTRIES {
            entries.drain(0..entries.len() - MAX_LOG_ENTRIES);
        }
    }

    /// Get logs for a server
    pub fn get_logs(&self, server_id: &str) -> Vec<String> {
        self.server_logs
            .lock()
            .get(server_id)
            .cloned()
            .unwrap_or_default()
    }

    /// Clear logs for a server
    pub fn clear_logs(&self, server_id: &str) {
        self.server_logs.lock().remove(server_id);
    }

    /// Take the diagnostics receiver (can only be done once)
    pub fn take_diagnostics_receiver(&self) -> Option<mpsc::UnboundedReceiver<DiagnosticsEvent>> {
        self.diagnostics_rx.lock().take()
    }

    /// Stop all language servers synchronously (for cleanup on exit)
    pub fn stop_all_servers(&self) -> Result<(), String> {
        // Clear language mapping
        self.language_clients.lock().clear();

        // Get all clients and trigger shutdown
        let clients: Vec<_> = self.clients.lock().drain().collect();

        for (server_id, client) in clients {
            // Use blocking spawn to wait for shutdown
            let _ = std::thread::spawn(move || {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build();
                if let Ok(rt) = rt {
                    let _ = rt.block_on(client.shutdown());
                }
            })
            .join();
            tracing::info!("LSP server {} stopped", server_id);
        }

        Ok(())
    }

    /// Get all clients for a specific language
    pub fn get_clients_for_language(&self, language: &str) -> Vec<Arc<LspClient>> {
        let language_clients = self.language_clients.lock();
        let clients = self.clients.lock();

        language_clients
            .get(language)
            .map(|server_ids| {
                server_ids
                    .iter()
                    .filter_map(|id| clients.get(id).cloned())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Register a client for a language
    fn register_client_for_language(&self, language: &str, server_id: &str) {
        let mut language_clients = self.language_clients.lock();
        language_clients
            .entry(language.to_string())
            .or_insert_with(Vec::new)
            .push(server_id.to_string());
    }

    /// Unregister a client from all languages
    fn unregister_client(&self, server_id: &str) {
        let mut language_clients = self.language_clients.lock();
        for server_ids in language_clients.values_mut() {
            server_ids.retain(|id| id != server_id);
        }
        // Clean up empty language entries
        language_clients.retain(|_, ids| !ids.is_empty());
    }
}

impl Default for LspState {
    fn default() -> Self {
        Self::new()
    }
}

/// Start a language server
#[tauri::command]
pub async fn lsp_start_server(
    config: LanguageServerConfig,
    state: State<'_, LspState>,
) -> Result<ServerInfo, String> {
    let server_id = config.id.clone();
    let language_id = config.language_id.clone();

    // Check if server is already running
    {
        let clients = state.clients.lock();
        if let Some(client) = clients.get(&server_id) {
            return Ok(client.info());
        }
    }

    // Create and start the client
    let client = LspClient::new(config, Some(state.diagnostics_tx.clone()))
        .map_err(|e| format!("Failed to start language server: {}", e))?;

    // Initialize the server
    client
        .initialize()
        .await
        .map_err(|e| format!("Failed to initialize language server: {}", e))?;

    let info = client.info();
    let client = Arc::new(client);

    // Store the client
    state.clients.lock().insert(server_id.clone(), client);

    // Register client for language (multi-provider support)
    state.register_client_for_language(&language_id, &server_id);
    info!(
        "Registered LSP server {} for language {}",
        server_id, language_id
    );

    Ok(info)
}

/// Stop a language server
#[tauri::command]
pub async fn lsp_stop_server(server_id: String, state: State<'_, LspState>) -> Result<(), String> {
    // Unregister from language mapping first
    state.unregister_client(&server_id);

    let client = state.clients.lock().remove(&server_id);

    if let Some(client) = client {
        client
            .shutdown()
            .await
            .map_err(|e| format!("Failed to shutdown server: {}", e))?;
    }

    Ok(())
}

/// Stop all language servers
#[tauri::command]
pub async fn lsp_stop_all_servers(state: State<'_, LspState>) -> Result<(), String> {
    // Clear language mapping
    state.language_clients.lock().clear();

    let clients: Vec<_> = state.clients.lock().drain().collect();

    for (_, client) in clients {
        if let Err(e) = client.shutdown().await {
            error!("Failed to shutdown server: {}", e);
        }
    }

    Ok(())
}

/// Get list of running servers
#[tauri::command]
pub fn lsp_list_servers(state: State<'_, LspState>) -> Vec<ServerInfo> {
    state.clients.lock().values().map(|c| c.info()).collect()
}

/// Get server info
#[tauri::command]
pub fn lsp_get_server_info(server_id: String, state: State<'_, LspState>) -> Option<ServerInfo> {
    state.clients.lock().get(&server_id).map(|c| c.info())
}

/// Notify that a document was opened
#[tauri::command]
pub fn lsp_did_open(
    server_id: String,
    params: DidOpenParams,
    state: State<'_, LspState>,
) -> Result<(), String> {
    let clients = state.clients.lock();
    let client = clients
        .get(&server_id)
        .ok_or_else(|| format!("Server not found: {}", server_id))?;

    client
        .did_open(params)
        .map_err(|e| format!("Failed to send didOpen: {}", e))
}

/// Notify that a document was changed
#[tauri::command]
pub fn lsp_did_change(
    server_id: String,
    params: DidChangeParams,
    state: State<'_, LspState>,
) -> Result<(), String> {
    let clients = state.clients.lock();
    let client = clients
        .get(&server_id)
        .ok_or_else(|| format!("Server not found: {}", server_id))?;

    client
        .did_change(params)
        .map_err(|e| format!("Failed to send didChange: {}", e))
}

/// Notify that a document was saved
#[tauri::command]
pub fn lsp_did_save(
    server_id: String,
    params: DidSaveParams,
    state: State<'_, LspState>,
) -> Result<(), String> {
    let clients = state.clients.lock();
    let client = clients
        .get(&server_id)
        .ok_or_else(|| format!("Server not found: {}", server_id))?;

    client
        .did_save(params)
        .map_err(|e| format!("Failed to send didSave: {}", e))
}

/// Notify that a document was closed
#[tauri::command]
pub fn lsp_did_close(
    server_id: String,
    params: DidCloseParams,
    state: State<'_, LspState>,
) -> Result<(), String> {
    let clients = state.clients.lock();
    let client = clients
        .get(&server_id)
        .ok_or_else(|| format!("Server not found: {}", server_id))?;

    client
        .did_close(params)
        .map_err(|e| format!("Failed to send didClose: {}", e))
}

/// Request completions
#[tauri::command]
pub async fn lsp_completion(
    server_id: String,
    params: CompletionParams,
    state: State<'_, LspState>,
) -> Result<CompletionResult, String> {
    let client = {
        let clients = state.clients.lock();
        clients
            .get(&server_id)
            .cloned()
            .ok_or_else(|| format!("Server not found: {}", server_id))?
    };

    client
        .completion(params)
        .await
        .map_err(|e| format!("Completion request failed: {}", e))
}

/// Request hover information
#[tauri::command]
pub async fn lsp_hover(
    server_id: String,
    params: TextDocumentPositionParams,
    state: State<'_, LspState>,
) -> Result<Option<HoverInfo>, String> {
    let client = {
        let clients = state.clients.lock();
        clients
            .get(&server_id)
            .cloned()
            .ok_or_else(|| format!("Server not found: {}", server_id))?
    };

    client
        .hover(params)
        .await
        .map_err(|e| format!("Hover request failed: {}", e))
}

/// Request definition locations
#[tauri::command]
pub async fn lsp_definition(
    server_id: String,
    params: TextDocumentPositionParams,
    state: State<'_, LspState>,
) -> Result<DefinitionResult, String> {
    let client = {
        let clients = state.clients.lock();
        clients
            .get(&server_id)
            .cloned()
            .ok_or_else(|| format!("Server not found: {}", server_id))?
    };

    client
        .definition(params)
        .await
        .map_err(|e| format!("Definition request failed: {}", e))
}

/// Request references
#[tauri::command]
pub async fn lsp_references(
    server_id: String,
    params: TextDocumentPositionParams,
    state: State<'_, LspState>,
) -> Result<ReferencesResult, String> {
    let client = {
        let clients = state.clients.lock();
        clients
            .get(&server_id)
            .cloned()
            .ok_or_else(|| format!("Server not found: {}", server_id))?
    };

    client
        .references(params)
        .await
        .map_err(|e| format!("References request failed: {}", e))
}

/// Request type definition
#[tauri::command]
pub async fn lsp_type_definition(
    server_id: String,
    params: TextDocumentPositionParams,
    state: State<'_, LspState>,
) -> Result<TypeDefinitionResult, String> {
    let client = {
        let clients = state.clients.lock();
        clients
            .get(&server_id)
            .cloned()
            .ok_or_else(|| format!("Server not found: {}", server_id))?
    };

    client
        .type_definition(params)
        .await
        .map_err(|e| format!("Type definition request failed: {}", e))
}

/// Request implementation
#[tauri::command]
pub async fn lsp_implementation(
    server_id: String,
    params: TextDocumentPositionParams,
    state: State<'_, LspState>,
) -> Result<ImplementationResult, String> {
    let client = {
        let clients = state.clients.lock();
        clients
            .get(&server_id)
            .cloned()
            .ok_or_else(|| format!("Server not found: {}", server_id))?
    };

    client
        .implementation(params)
        .await
        .map_err(|e| format!("Implementation request failed: {}", e))
}

/// Request signature help
#[tauri::command]
pub async fn lsp_signature_help(
    server_id: String,
    params: SignatureHelpParams,
    state: State<'_, LspState>,
) -> Result<Option<SignatureHelp>, String> {
    let client = {
        let clients = state.clients.lock();
        clients
            .get(&server_id)
            .cloned()
            .ok_or_else(|| format!("Server not found: {}", server_id))?
    };

    client
        .signature_help(params)
        .await
        .map_err(|e| format!("Signature help request failed: {}", e))
}

/// Rename symbol
#[tauri::command]
pub async fn lsp_rename(
    server_id: String,
    params: RenameParams,
    state: State<'_, LspState>,
) -> Result<WorkspaceEdit, String> {
    let client = {
        let clients = state.clients.lock();
        clients
            .get(&server_id)
            .cloned()
            .ok_or_else(|| format!("Server not found: {}", server_id))?
    };

    client
        .rename(params)
        .await
        .map_err(|e| format!("Rename request failed: {}", e))
}

/// Request code actions
#[tauri::command]
pub async fn lsp_code_action(
    server_id: String,
    params: CodeActionParams,
    state: State<'_, LspState>,
) -> Result<CodeActionResult, String> {
    let client = {
        let clients = state.clients.lock();
        clients
            .get(&server_id)
            .cloned()
            .ok_or_else(|| format!("Server not found: {}", server_id))?
    };

    client
        .code_action(params)
        .await
        .map_err(|e| format!("Code action request failed: {}", e))
}

/// Format document
#[tauri::command]
pub async fn lsp_format(
    server_id: String,
    params: FormattingParams,
    state: State<'_, LspState>,
) -> Result<FormattingResult, String> {
    let client = {
        let clients = state.clients.lock();
        clients
            .get(&server_id)
            .cloned()
            .ok_or_else(|| format!("Server not found: {}", server_id))?
    };

    client
        .format(params)
        .await
        .map_err(|e| format!("Format request failed: {}", e))
}

/// Format document range
#[tauri::command]
pub async fn lsp_format_range(
    server_id: String,
    params: RangeFormattingParams,
    state: State<'_, LspState>,
) -> Result<FormattingResult, String> {
    let client = {
        let clients = state.clients.lock();
        clients
            .get(&server_id)
            .cloned()
            .ok_or_else(|| format!("Server not found: {}", server_id))?
    };

    client
        .format_range(params)
        .await
        .map_err(|e| format!("Range format request failed: {}", e))
}

/// Execute a command (workspace/executeCommand)
#[tauri::command]
pub async fn lsp_execute_command(
    server_id: String,
    command: String,
    arguments: Option<Vec<serde_json::Value>>,
    state: State<'_, LspState>,
) -> Result<serde_json::Value, String> {
    let client = {
        let clients = state.clients.lock();
        clients
            .get(&server_id)
            .cloned()
            .ok_or_else(|| format!("Server not found: {}", server_id))?
    };

    client
        .execute_command(&command, arguments)
        .await
        .map_err(|e| format!("Execute command failed: {}", e))
}

/// Restart a language server
#[tauri::command]
pub async fn lsp_restart(
    server_id: String,
    state: State<'_, LspState>,
) -> Result<ServerInfo, String> {
    // Get the current client's config
    let config = {
        let clients = state.clients.lock();
        let client = clients
            .get(&server_id)
            .ok_or_else(|| format!("Server not found: {}", server_id))?;
        client.config.clone()
    };

    // Stop the server
    {
        let client = state.clients.lock().remove(&server_id);
        if let Some(client) = client {
            client
                .shutdown()
                .await
                .map_err(|e| format!("Failed to shutdown server: {}", e))?;
        }
    }

    // Start a new server with the same config
    let client = LspClient::new(config.clone(), Some(state.diagnostics_tx.clone()))
        .map_err(|e| format!("Failed to start language server: {}", e))?;

    // Initialize the server
    client
        .initialize()
        .await
        .map_err(|e| format!("Failed to initialize language server: {}", e))?;

    let info = client.info();
    let client = Arc::new(client);

    // Store the client
    state.clients.lock().insert(server_id, client);

    Ok(info)
}

/// Get server logs
#[tauri::command]
pub fn lsp_get_logs(server_id: String, state: State<'_, LspState>) -> Result<Vec<String>, String> {
    // Check if server exists
    let clients = state.clients.lock();
    if !clients.contains_key(&server_id) {
        return Err(format!("Server not found: {}", server_id));
    }
    drop(clients); // Release lock before getting logs
    Ok(state.get_logs(&server_id))
}

/// Clear server logs
#[tauri::command]
pub fn lsp_clear_logs(server_id: String, state: State<'_, LspState>) -> Result<(), String> {
    // Check if server exists
    let clients = state.clients.lock();
    if !clients.contains_key(&server_id) {
        return Err(format!("Server not found: {}", server_id));
    }
    drop(clients);
    state.clear_logs(&server_id);
    Ok(())
}

// ============================================================================
// Multi-Provider LSP Commands
// ============================================================================
// These commands query all LSP servers registered for a language and merge
// the results, similar to VS Code's multi-provider support.

/// Get list of servers for a specific language
#[tauri::command]
pub fn lsp_get_servers_for_language(
    language: String,
    state: State<'_, LspState>,
) -> Vec<ServerInfo> {
    state
        .get_clients_for_language(&language)
        .iter()
        .map(|c| c.info())
        .collect()
}

/// Request completions from all providers for a language and merge results
#[tauri::command]
pub async fn lsp_multi_completion(
    language: String,
    params: CompletionParams,
    state: State<'_, LspState>,
) -> Result<CompletionResult, String> {
    let clients = state.get_clients_for_language(&language);

    if clients.is_empty() {
        return Ok(CompletionResult {
            items: vec![],
            is_incomplete: false,
        });
    }

    // Query all clients in parallel
    let futures: Vec<_> = clients
        .iter()
        .map(|client| {
            let params = params.clone();
            let client = client.clone();
            async move { client.completion(params).await }
        })
        .collect();

    let results = futures::future::join_all(futures).await;

    // Merge results from all providers
    let mut all_items: Vec<CompletionItem> = Vec::new();
    let mut is_incomplete = false;

    for result in results {
        match result {
            Ok(completion_result) => {
                all_items.extend(completion_result.items);
                is_incomplete = is_incomplete || completion_result.is_incomplete;
            }
            Err(e) => {
                warn!("Multi-provider completion: one provider failed: {}", e);
            }
        }
    }

    // Sort by sort_text/label for consistent ordering
    all_items.sort_by(|a, b| {
        let a_sort = a.sort_text.as_ref().unwrap_or(&a.label);
        let b_sort = b.sort_text.as_ref().unwrap_or(&b.label);
        a_sort.cmp(b_sort)
    });

    // Deduplicate by label (keep first occurrence which has higher priority after sort)
    let mut seen_labels: HashSet<String> = HashSet::new();
    all_items.retain(|item| seen_labels.insert(item.label.clone()));

    Ok(CompletionResult {
        items: all_items,
        is_incomplete,
    })
}

/// Request hover information from all providers and concatenate results
#[tauri::command]
pub async fn lsp_multi_hover(
    language: String,
    params: TextDocumentPositionParams,
    state: State<'_, LspState>,
) -> Result<Option<HoverInfo>, String> {
    let clients = state.get_clients_for_language(&language);

    if clients.is_empty() {
        return Ok(None);
    }

    // Query all clients in parallel
    let futures: Vec<_> = clients
        .iter()
        .map(|client| {
            let params = params.clone();
            let client = client.clone();
            async move { client.hover(params).await }
        })
        .collect();

    let results = futures::future::join_all(futures).await;

    // Collect and concatenate hover contents
    let mut contents_parts: Vec<String> = Vec::new();
    let mut range: Option<Range> = None;

    for result in results {
        match result {
            Ok(Some(hover_info)) => {
                if !hover_info.contents.is_empty() {
                    contents_parts.push(hover_info.contents);
                }
                // Use the first range we find
                if range.is_none() {
                    range = hover_info.range;
                }
            }
            Ok(None) => {}
            Err(e) => {
                warn!("Multi-provider hover: one provider failed: {}", e);
            }
        }
    }

    if contents_parts.is_empty() {
        return Ok(None);
    }

    // Join contents with separator
    let contents = contents_parts.join("\n\n---\n\n");

    Ok(Some(HoverInfo { contents, range }))
}

/// Request definition locations from all providers and return all
#[tauri::command]
pub async fn lsp_multi_definition(
    language: String,
    params: TextDocumentPositionParams,
    state: State<'_, LspState>,
) -> Result<DefinitionResult, String> {
    let clients = state.get_clients_for_language(&language);

    if clients.is_empty() {
        return Ok(DefinitionResult { locations: vec![] });
    }

    // Query all clients in parallel
    let futures: Vec<_> = clients
        .iter()
        .map(|client| {
            let params = params.clone();
            let client = client.clone();
            async move { client.definition(params).await }
        })
        .collect();

    let results = futures::future::join_all(futures).await;

    // Merge all locations
    let mut all_locations: Vec<Location> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for result in results {
        match result {
            Ok(def_result) => {
                for loc in def_result.locations {
                    // Deduplicate by URI + range
                    let key = format!(
                        "{}:{}:{}-{}:{}",
                        loc.uri,
                        loc.range.start.line,
                        loc.range.start.character,
                        loc.range.end.line,
                        loc.range.end.character
                    );
                    if seen.insert(key) {
                        all_locations.push(loc);
                    }
                }
            }
            Err(e) => {
                warn!("Multi-provider definition: one provider failed: {}", e);
            }
        }
    }

    Ok(DefinitionResult {
        locations: all_locations,
    })
}

/// Request references from all providers and merge results
#[tauri::command]
pub async fn lsp_multi_references(
    language: String,
    params: TextDocumentPositionParams,
    state: State<'_, LspState>,
) -> Result<ReferencesResult, String> {
    let clients = state.get_clients_for_language(&language);

    if clients.is_empty() {
        return Ok(ReferencesResult { locations: vec![] });
    }

    // Query all clients in parallel
    let futures: Vec<_> = clients
        .iter()
        .map(|client| {
            let params = params.clone();
            let client = client.clone();
            async move { client.references(params).await }
        })
        .collect();

    let results = futures::future::join_all(futures).await;

    // Merge and deduplicate all locations
    let mut all_locations: Vec<Location> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for result in results {
        match result {
            Ok(ref_result) => {
                for loc in ref_result.locations {
                    // Deduplicate by URI + range
                    let key = format!(
                        "{}:{}:{}-{}:{}",
                        loc.uri,
                        loc.range.start.line,
                        loc.range.start.character,
                        loc.range.end.line,
                        loc.range.end.character
                    );
                    if seen.insert(key) {
                        all_locations.push(loc);
                    }
                }
            }
            Err(e) => {
                warn!("Multi-provider references: one provider failed: {}", e);
            }
        }
    }

    Ok(ReferencesResult {
        locations: all_locations,
    })
}

/// Request type definition from all providers and merge results
#[tauri::command]
pub async fn lsp_multi_type_definition(
    language: String,
    params: TextDocumentPositionParams,
    state: State<'_, LspState>,
) -> Result<TypeDefinitionResult, String> {
    let clients = state.get_clients_for_language(&language);

    if clients.is_empty() {
        return Ok(TypeDefinitionResult { locations: vec![] });
    }

    // Query all clients in parallel
    let futures: Vec<_> = clients
        .iter()
        .map(|client| {
            let params = params.clone();
            let client = client.clone();
            async move { client.type_definition(params).await }
        })
        .collect();

    let results = futures::future::join_all(futures).await;

    // Merge and deduplicate all locations
    let mut all_locations: Vec<Location> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for result in results {
        match result {
            Ok(typedef_result) => {
                for loc in typedef_result.locations {
                    // Deduplicate by URI + range
                    let key = format!(
                        "{}:{}:{}-{}:{}",
                        loc.uri,
                        loc.range.start.line,
                        loc.range.start.character,
                        loc.range.end.line,
                        loc.range.end.character
                    );
                    if seen.insert(key) {
                        all_locations.push(loc);
                    }
                }
            }
            Err(e) => {
                warn!("Multi-provider type definition: one provider failed: {}", e);
            }
        }
    }

    Ok(TypeDefinitionResult {
        locations: all_locations,
    })
}

/// Request implementation from all providers and merge results
#[tauri::command]
pub async fn lsp_multi_implementation(
    language: String,
    params: TextDocumentPositionParams,
    state: State<'_, LspState>,
) -> Result<ImplementationResult, String> {
    let clients = state.get_clients_for_language(&language);

    if clients.is_empty() {
        return Ok(ImplementationResult { locations: vec![] });
    }

    // Query all clients in parallel
    let futures: Vec<_> = clients
        .iter()
        .map(|client| {
            let params = params.clone();
            let client = client.clone();
            async move { client.implementation(params).await }
        })
        .collect();

    let results = futures::future::join_all(futures).await;

    // Merge and deduplicate all locations
    let mut all_locations: Vec<Location> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for result in results {
        match result {
            Ok(impl_result) => {
                for loc in impl_result.locations {
                    // Deduplicate by URI + range
                    let key = format!(
                        "{}:{}:{}-{}:{}",
                        loc.uri,
                        loc.range.start.line,
                        loc.range.start.character,
                        loc.range.end.line,
                        loc.range.end.character
                    );
                    if seen.insert(key) {
                        all_locations.push(loc);
                    }
                }
            }
            Err(e) => {
                warn!("Multi-provider implementation: one provider failed: {}", e);
            }
        }
    }

    Ok(ImplementationResult {
        locations: all_locations,
    })
}

/// Request code actions from all providers and merge results
#[tauri::command]
pub async fn lsp_multi_code_action(
    language: String,
    params: CodeActionParams,
    state: State<'_, LspState>,
) -> Result<CodeActionResult, String> {
    let clients = state.get_clients_for_language(&language);

    if clients.is_empty() {
        return Ok(CodeActionResult { actions: vec![] });
    }

    // Query all clients in parallel
    let futures: Vec<_> = clients
        .iter()
        .map(|client| {
            let params = params.clone();
            let client = client.clone();
            async move { client.code_action(params).await }
        })
        .collect();

    let results = futures::future::join_all(futures).await;

    // Merge all code actions
    let mut all_actions: Vec<CodeAction> = Vec::new();
    let mut seen_titles: HashSet<String> = HashSet::new();

    for result in results {
        match result {
            Ok(action_result) => {
                for action in action_result.actions {
                    // Deduplicate by title
                    if seen_titles.insert(action.title.clone()) {
                        all_actions.push(action);
                    }
                }
            }
            Err(e) => {
                warn!("Multi-provider code action: one provider failed: {}", e);
            }
        }
    }

    // Sort: preferred actions first, then alphabetically
    all_actions.sort_by(|a, b| match (a.is_preferred, b.is_preferred) {
        (Some(true), Some(false)) => std::cmp::Ordering::Less,
        (Some(false), Some(true)) => std::cmp::Ordering::Greater,
        _ => a.title.cmp(&b.title),
    });

    Ok(CodeActionResult {
        actions: all_actions,
    })
}

// ============================================================================
// CodeLens Commands
// ============================================================================

/// Request code lenses for a document
#[tauri::command]
pub async fn lsp_code_lens(
    server_id: String,
    params: CodeLensParams,
    state: State<'_, LspState>,
) -> Result<CodeLensResult, String> {
    let client = {
        let clients = state.clients.lock();
        clients
            .get(&server_id)
            .cloned()
            .ok_or_else(|| format!("Server not found: {}", server_id))?
    };

    let uri = format!("file://{}", params.uri.replace('\\', "/"));
    let lenses = client
        .code_lens(&uri)
        .await
        .map_err(|e| format!("Code lens request failed: {}", e))?;

    Ok(CodeLensResult { lenses })
}

/// Request code lenses from all providers for a language and merge results
#[tauri::command]
pub async fn lsp_multi_code_lens(
    language: String,
    params: CodeLensParams,
    state: State<'_, LspState>,
) -> Result<CodeLensResult, String> {
    let clients = state.get_clients_for_language(&language);

    if clients.is_empty() {
        return Ok(CodeLensResult { lenses: vec![] });
    }

    let uri = format!("file://{}", params.uri.replace('\\', "/"));

    // Query all clients in parallel
    let futures: Vec<_> = clients
        .iter()
        .map(|client| {
            let uri = uri.clone();
            let client = client.clone();
            async move { client.code_lens(&uri).await }
        })
        .collect();

    let results = futures::future::join_all(futures).await;

    // Merge all code lenses
    let mut all_lenses: Vec<CodeLens> = Vec::new();

    for result in results {
        match result {
            Ok(lenses) => {
                all_lenses.extend(lenses);
            }
            Err(e) => {
                warn!("Multi-provider code lens: one provider failed: {}", e);
            }
        }
    }

    // Sort by line number for consistent display
    all_lenses.sort_by(|a, b| {
        a.range
            .start
            .line
            .cmp(&b.range.start.line)
            .then(a.range.start.character.cmp(&b.range.start.character))
    });

    Ok(CodeLensResult { lenses: all_lenses })
}

/// Resolve a code lens (fill in command details)
#[tauri::command]
pub async fn lsp_code_lens_resolve(
    server_id: String,
    lens: CodeLens,
    state: State<'_, LspState>,
) -> Result<CodeLens, String> {
    let client = {
        let clients = state.clients.lock();
        clients
            .get(&server_id)
            .cloned()
            .ok_or_else(|| format!("Server not found: {}", server_id))?
    };

    client
        .code_lens_resolve(lens)
        .await
        .map_err(|e| format!("Code lens resolve failed: {}", e))
}

// ============================================================================
// Semantic Tokens Commands
// ============================================================================

/// Request semantic tokens for a document (full)
#[tauri::command]
pub async fn lsp_semantic_tokens(
    server_id: String,
    params: SemanticTokensParams,
    state: State<'_, LspState>,
) -> Result<SemanticTokensResult, String> {
    let client = {
        let clients = state.clients.lock();
        clients
            .get(&server_id)
            .cloned()
            .ok_or_else(|| format!("Server not found: {}", server_id))?
    };

    let uri = format!("file://{}", params.uri.replace('\\', "/"));
    client
        .semantic_tokens_full(&uri)
        .await
        .map_err(|e| format!("Semantic tokens request failed: {}", e))
}

/// Request semantic tokens from all providers for a language
#[tauri::command]
pub async fn lsp_multi_semantic_tokens(
    language: String,
    params: SemanticTokensParams,
    state: State<'_, LspState>,
) -> Result<SemanticTokensResult, String> {
    let clients = state.get_clients_for_language(&language);

    if clients.is_empty() {
        return Ok(SemanticTokensResult {
            data: vec![],
            result_id: None,
        });
    }

    let uri = format!("file://{}", params.uri.replace('\\', "/"));

    // Query first client that returns non-empty results
    // (semantic tokens from multiple providers can't be easily merged)
    for client in clients {
        match client.semantic_tokens_full(&uri).await {
            Ok(result) if !result.data.is_empty() => {
                return Ok(result);
            }
            Ok(_) => continue,
            Err(e) => {
                warn!("Multi-provider semantic tokens: one provider failed: {}", e);
            }
        }
    }

    Ok(SemanticTokensResult {
        data: vec![],
        result_id: None,
    })
}

/// Setup LSP event listeners
pub fn setup_lsp_events(app: &AppHandle) {
    let state = app.state::<LspState>();

    if let Some(mut rx) = state.take_diagnostics_receiver() {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            while let Some(event) = rx.recv().await {
                // Emit diagnostics to the frontend
                if let Err(e) = app.emit("lsp:diagnostics", &event) {
                    error!("Failed to emit diagnostics event: {}", e);
                }
            }
        });
    }
}

/// LSP Symbol Kind (matches LSP specification)
#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(u8)]
enum SymbolKind {
    File = 1,
    Module = 2,
    Namespace = 3,
    Package = 4,
    Class = 5,
    Method = 6,
    Property = 7,
    Field = 8,
    Constructor = 9,
    Enum = 10,
    Interface = 11,
    Function = 12,
    Variable = 13,
    Constant = 14,
    String = 15,
    Number = 16,
    Boolean = 17,
    Array = 18,
    Object = 19,
    Key = 20,
    Null = 21,
    EnumMember = 22,
    Struct = 23,
    Event = 24,
    Operator = 25,
    TypeParameter = 26,
}

/// Document symbol structure matching LSP DocumentSymbol
#[derive(Debug, Clone, serde::Serialize)]
struct DocumentSymbol {
    name: String,
    detail: Option<String>,
    kind: u8,
    range: LspRange,
    #[serde(rename = "selectionRange")]
    selection_range: LspRange,
    children: Vec<DocumentSymbol>,
}

#[derive(Debug, Clone, serde::Serialize)]
struct LspRange {
    start: LspPosition,
    end: LspPosition,
}

#[derive(Debug, Clone, serde::Serialize)]
struct LspPosition {
    line: u32,
    character: u32,
}

/// Pattern definition for symbol extraction
struct SymbolPattern {
    pattern: regex::Regex,
    kind: SymbolKind,
    name_group: usize,
}

/// Get document symbols - tries real LSP first, falls back to regex parsing
#[tauri::command]
pub async fn lsp_document_symbols(
    state: State<'_, LspState>,
    file_path: Option<String>,
    content: String,
    language: String,
    server_id: Option<String>,
) -> Result<Vec<serde_json::Value>, String> {
    // Try to use real LSP if we have a server_id and file_path
    if let (Some(sid), Some(fp)) = (&server_id, &file_path) {
        let client = {
            let clients = state.clients.lock();
            clients.get(sid).cloned()
        };

        if let Some(client) = client {
            // Build the file URI
            let uri = format!("file://{}", fp.replace('\\', "/"));

            match client.document_symbols(&uri).await {
                Ok(symbols) if !symbols.is_empty() => {
                    info!("Got {} symbols from LSP for {}", symbols.len(), fp);
                    return Ok(symbols);
                }
                Ok(_) => {
                    // Empty result from LSP, fall back to regex
                    info!(
                        "LSP returned empty symbols for {}, falling back to regex",
                        fp
                    );
                }
                Err(e) => {
                    // LSP failed, fall back to regex
                    info!(
                        "LSP document symbols failed for {}: {}, falling back to regex",
                        fp, e
                    );
                }
            }
        }
    }

    // Fallback to regex-based parsing
    let symbols = parse_document_symbols(&content, &language);

    // Convert to JSON values
    let json_symbols: Vec<serde_json::Value> = symbols
        .into_iter()
        .map(|s| serde_json::to_value(s).unwrap_or_default())
        .collect();

    Ok(json_symbols)
}

/// Parse document symbols from content based on language
fn parse_document_symbols(content: &str, language: &str) -> Vec<DocumentSymbol> {
    let patterns = get_patterns_for_language(language);
    let lines: Vec<&str> = content.lines().collect();
    let mut symbols = Vec::new();

    for (line_idx, line) in lines.iter().enumerate() {
        for pattern_def in &patterns {
            if let Some(captures) = pattern_def.pattern.captures(line) {
                if let Some(name_match) = captures.get(pattern_def.name_group) {
                    let name = name_match.as_str().to_string();
                    let start_col = name_match.start() as u32;
                    let end_col = name_match.end() as u32;

                    let symbol = DocumentSymbol {
                        name,
                        detail: None,
                        kind: pattern_def.kind as u8,
                        range: LspRange {
                            start: LspPosition {
                                line: line_idx as u32,
                                character: 0,
                            },
                            end: LspPosition {
                                line: line_idx as u32,
                                character: line.len() as u32,
                            },
                        },
                        selection_range: LspRange {
                            start: LspPosition {
                                line: line_idx as u32,
                                character: start_col,
                            },
                            end: LspPosition {
                                line: line_idx as u32,
                                character: end_col,
                            },
                        },
                        children: vec![],
                    };
                    symbols.push(symbol);
                    break; // Only match once per line
                }
            }
        }
    }

    symbols
}

/// Get regex patterns for a specific language
fn get_patterns_for_language(language: &str) -> Vec<SymbolPattern> {
    match language {
        "typescript" | "typescriptreact" | "tsx" => get_typescript_patterns(),
        "javascript" | "javascriptreact" | "jsx" => get_javascript_patterns(),
        "python" => get_python_patterns(),
        "rust" => get_rust_patterns(),
        "go" => get_go_patterns(),
        "java" => get_java_patterns(),
        "c" | "cpp" | "c++" => get_cpp_patterns(),
        "csharp" | "cs" => get_csharp_patterns(),
        "ruby" => get_ruby_patterns(),
        "php" => get_php_patterns(),
        _ => get_generic_patterns(),
    }
}

fn get_typescript_patterns() -> Vec<SymbolPattern> {
    vec![
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*(?:export\s+)?(?:default\s+)?class\s+(\w+)").unwrap(),
            kind: SymbolKind::Class,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*(?:export\s+)?interface\s+(\w+)").unwrap(),
            kind: SymbolKind::Interface,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*(?:export\s+)?type\s+(\w+)").unwrap(),
            kind: SymbolKind::TypeParameter,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*(?:export\s+)?enum\s+(\w+)").unwrap(),
            kind: SymbolKind::Enum,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*(?:export\s+)?(?:async\s+)?function\s+(\w+)").unwrap(),
            kind: SymbolKind::Function,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*(?:export\s+)?const\s+(\w+)\s*=\s*(?:async\s+)?\(")
                .unwrap(),
            kind: SymbolKind::Function,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*(?:export\s+)?(?:const|let|var)\s+(\w+)\s*=").unwrap(),
            kind: SymbolKind::Variable,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(
                r"^\s+(?:public|private|protected)?\s*(?:static\s+)?(?:async\s+)?(\w+)\s*\(",
            )
            .unwrap(),
            kind: SymbolKind::Method,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(
                r"^\s+(?:public|private|protected)?\s*(?:static\s+)?(?:readonly\s+)?(\w+)\s*[=:;]",
            )
            .unwrap(),
            kind: SymbolKind::Property,
            name_group: 1,
        },
    ]
}

fn get_javascript_patterns() -> Vec<SymbolPattern> {
    vec![
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*(?:export\s+)?(?:default\s+)?class\s+(\w+)").unwrap(),
            kind: SymbolKind::Class,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*(?:export\s+)?(?:async\s+)?function\s+(\w+)").unwrap(),
            kind: SymbolKind::Function,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*(?:export\s+)?const\s+(\w+)\s*=\s*(?:async\s+)?\(")
                .unwrap(),
            kind: SymbolKind::Function,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*(?:export\s+)?(?:const|let|var)\s+(\w+)\s*=").unwrap(),
            kind: SymbolKind::Variable,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s+(?:async\s+)?(\w+)\s*\(").unwrap(),
            kind: SymbolKind::Method,
            name_group: 1,
        },
    ]
}

fn get_python_patterns() -> Vec<SymbolPattern> {
    vec![
        SymbolPattern {
            pattern: regex::Regex::new(r"^class\s+(\w+)").unwrap(),
            kind: SymbolKind::Class,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^(?:async\s+)?def\s+(\w+)").unwrap(),
            kind: SymbolKind::Function,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s+(?:async\s+)?def\s+(\w+)").unwrap(),
            kind: SymbolKind::Method,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^(\w+)\s*=").unwrap(),
            kind: SymbolKind::Variable,
            name_group: 1,
        },
    ]
}

fn get_rust_patterns() -> Vec<SymbolPattern> {
    vec![
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*(?:pub\s+)?struct\s+(\w+)").unwrap(),
            kind: SymbolKind::Struct,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*(?:pub\s+)?enum\s+(\w+)").unwrap(),
            kind: SymbolKind::Enum,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*(?:pub\s+)?trait\s+(\w+)").unwrap(),
            kind: SymbolKind::Interface,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*impl(?:\s+<[^>]+>)?\s+(\w+)").unwrap(),
            kind: SymbolKind::Class,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*(?:pub\s+)?(?:async\s+)?fn\s+(\w+)").unwrap(),
            kind: SymbolKind::Function,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*(?:pub\s+)?mod\s+(\w+)").unwrap(),
            kind: SymbolKind::Module,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*(?:pub\s+)?const\s+(\w+)").unwrap(),
            kind: SymbolKind::Constant,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*(?:pub\s+)?static\s+(\w+)").unwrap(),
            kind: SymbolKind::Variable,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*(?:pub\s+)?type\s+(\w+)").unwrap(),
            kind: SymbolKind::TypeParameter,
            name_group: 1,
        },
    ]
}

fn get_go_patterns() -> Vec<SymbolPattern> {
    vec![
        SymbolPattern {
            pattern: regex::Regex::new(r"^type\s+(\w+)\s+struct").unwrap(),
            kind: SymbolKind::Struct,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^type\s+(\w+)\s+interface").unwrap(),
            kind: SymbolKind::Interface,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^func\s+(\w+)").unwrap(),
            kind: SymbolKind::Function,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^func\s+\([^)]+\)\s+(\w+)").unwrap(),
            kind: SymbolKind::Method,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^package\s+(\w+)").unwrap(),
            kind: SymbolKind::Package,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*const\s+(\w+)").unwrap(),
            kind: SymbolKind::Constant,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*var\s+(\w+)").unwrap(),
            kind: SymbolKind::Variable,
            name_group: 1,
        },
    ]
}

fn get_java_patterns() -> Vec<SymbolPattern> {
    vec![
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*(?:public|private|protected)?\s*(?:static\s+)?(?:final\s+)?class\s+(\w+)").unwrap(),
            kind: SymbolKind::Class,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*(?:public|private|protected)?\s*interface\s+(\w+)").unwrap(),
            kind: SymbolKind::Interface,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*(?:public|private|protected)?\s*enum\s+(\w+)").unwrap(),
            kind: SymbolKind::Enum,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*(?:public|private|protected)?\s*(?:static\s+)?(?:final\s+)?(?:\w+(?:<[^>]+>)?)\s+(\w+)\s*\(").unwrap(),
            kind: SymbolKind::Method,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^package\s+([\w.]+)").unwrap(),
            kind: SymbolKind::Package,
            name_group: 1,
        },
    ]
}

fn get_cpp_patterns() -> Vec<SymbolPattern> {
    vec![
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*(?:class|struct)\s+(\w+)").unwrap(),
            kind: SymbolKind::Class,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*enum\s+(?:class\s+)?(\w+)").unwrap(),
            kind: SymbolKind::Enum,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*namespace\s+(\w+)").unwrap(),
            kind: SymbolKind::Namespace,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(
                r"^\s*(?:virtual\s+)?(?:\w+(?:<[^>]+>)?(?:\s*[*&])?)\s+(\w+)\s*\(",
            )
            .unwrap(),
            kind: SymbolKind::Function,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^#define\s+(\w+)").unwrap(),
            kind: SymbolKind::Constant,
            name_group: 1,
        },
    ]
}

fn get_csharp_patterns() -> Vec<SymbolPattern> {
    vec![
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*(?:public|private|protected|internal)?\s*(?:static\s+)?(?:partial\s+)?class\s+(\w+)").unwrap(),
            kind: SymbolKind::Class,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*(?:public|private|protected|internal)?\s*interface\s+(\w+)").unwrap(),
            kind: SymbolKind::Interface,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*(?:public|private|protected|internal)?\s*enum\s+(\w+)").unwrap(),
            kind: SymbolKind::Enum,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*(?:public|private|protected|internal)?\s*struct\s+(\w+)").unwrap(),
            kind: SymbolKind::Struct,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*(?:public|private|protected|internal)?\s*(?:static\s+)?(?:async\s+)?(?:\w+(?:<[^>]+>)?)\s+(\w+)\s*\(").unwrap(),
            kind: SymbolKind::Method,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^namespace\s+([\w.]+)").unwrap(),
            kind: SymbolKind::Namespace,
            name_group: 1,
        },
    ]
}

fn get_ruby_patterns() -> Vec<SymbolPattern> {
    vec![
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*class\s+(\w+)").unwrap(),
            kind: SymbolKind::Class,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*module\s+(\w+)").unwrap(),
            kind: SymbolKind::Module,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*def\s+(\w+)").unwrap(),
            kind: SymbolKind::Method,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*attr_(?:reader|writer|accessor)\s+:(\w+)").unwrap(),
            kind: SymbolKind::Property,
            name_group: 1,
        },
    ]
}

fn get_php_patterns() -> Vec<SymbolPattern> {
    vec![
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*(?:abstract\s+)?class\s+(\w+)").unwrap(),
            kind: SymbolKind::Class,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*interface\s+(\w+)").unwrap(),
            kind: SymbolKind::Interface,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*trait\s+(\w+)").unwrap(),
            kind: SymbolKind::Class,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(
                r"^\s*(?:public|private|protected)?\s*(?:static\s+)?function\s+(\w+)",
            )
            .unwrap(),
            kind: SymbolKind::Function,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^namespace\s+([\w\\]+)").unwrap(),
            kind: SymbolKind::Namespace,
            name_group: 1,
        },
    ]
}

fn get_generic_patterns() -> Vec<SymbolPattern> {
    vec![
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*(?:class|struct)\s+(\w+)").unwrap(),
            kind: SymbolKind::Class,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*(?:function|func|fn|def)\s+(\w+)").unwrap(),
            kind: SymbolKind::Function,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*(?:interface)\s+(\w+)").unwrap(),
            kind: SymbolKind::Interface,
            name_group: 1,
        },
        SymbolPattern {
            pattern: regex::Regex::new(r"^\s*(?:enum)\s+(\w+)").unwrap(),
            kind: SymbolKind::Enum,
            name_group: 1,
        },
    ]
}

// ============================================================================
// Document Highlights - Highlight all occurrences of a symbol
// ============================================================================

/// Document highlight kind
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DocumentHighlightKind {
    Text = 1,
    Read = 2,
    Write = 3,
}

/// A document highlight
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentHighlight {
    pub range: Range,
    pub kind: Option<u8>,
}

/// Request document highlights (all occurrences of symbol at position)
#[tauri::command]
pub async fn lsp_document_highlights(
    uri: String,
    position: Position,
    server_id: String,
    state: State<'_, LspState>,
) -> Result<Vec<DocumentHighlight>, String> {
    let client = {
        let clients = state.clients.lock();
        clients.get(&server_id).cloned()
    };

    let client = client.ok_or_else(|| format!("Server not found: {}", server_id))?;

    client
        .document_highlights(&uri, position)
        .await
        .map_err(|e| e.to_string())
}

/// Request document highlights from all providers for a language
#[tauri::command]
pub async fn lsp_multi_document_highlights(
    uri: String,
    position: Position,
    language: String,
    state: State<'_, LspState>,
) -> Result<Vec<DocumentHighlight>, String> {
    let clients = state.get_clients_for_language(&language);

    if clients.is_empty() {
        return Ok(vec![]);
    }

    let mut all_highlights = Vec::new();
    let mut seen_ranges: HashSet<String> = HashSet::new();

    for client in clients {
        match client.document_highlights(&uri, position.clone()).await {
            Ok(highlights) => {
                for highlight in highlights {
                    let range_key = format!(
                        "{}:{}:{}:{}",
                        highlight.range.start.line,
                        highlight.range.start.character,
                        highlight.range.end.line,
                        highlight.range.end.character
                    );
                    if !seen_ranges.contains(&range_key) {
                        seen_ranges.insert(range_key);
                        all_highlights.push(highlight);
                    }
                }
            }
            Err(e) => {
                warn!(
                    "Document highlights failed for {}: {}",
                    client.config.name, e
                );
            }
        }
    }

    Ok(all_highlights)
}

// ============================================================================
// Document Links - Clickable links in code
// ============================================================================

/// A document link
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentLink {
    pub range: Range,
    pub target: Option<String>,
    pub tooltip: Option<String>,
    pub data: Option<serde_json::Value>,
}

/// Request document links
#[tauri::command]
pub async fn lsp_document_links(
    uri: String,
    server_id: String,
    state: State<'_, LspState>,
) -> Result<Vec<DocumentLink>, String> {
    let client = {
        let clients = state.clients.lock();
        clients.get(&server_id).cloned()
    };

    let client = client.ok_or_else(|| format!("Server not found: {}", server_id))?;

    client.document_links(&uri).await.map_err(|e| e.to_string())
}

/// Request document links from all providers for a language
#[tauri::command]
pub async fn lsp_multi_document_links(
    uri: String,
    language: String,
    state: State<'_, LspState>,
) -> Result<Vec<DocumentLink>, String> {
    let clients = state.get_clients_for_language(&language);

    if clients.is_empty() {
        return Ok(vec![]);
    }

    let mut all_links = Vec::new();

    for client in clients {
        match client.document_links(&uri).await {
            Ok(links) => {
                all_links.extend(links);
            }
            Err(e) => {
                warn!("Document links failed for {}: {}", client.config.name, e);
            }
        }
    }

    Ok(all_links)
}

// ============================================================================
// Selection Ranges - Smart selection expansion
// ============================================================================

/// A selection range with parent
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SelectionRange {
    pub range: Range,
    pub parent: Option<Box<SelectionRange>>,
}

/// Request selection ranges for positions
#[tauri::command]
pub async fn lsp_selection_ranges(
    uri: String,
    positions: Vec<Position>,
    server_id: String,
    state: State<'_, LspState>,
) -> Result<Vec<SelectionRange>, String> {
    let client = {
        let clients = state.clients.lock();
        clients.get(&server_id).cloned()
    };

    let client = client.ok_or_else(|| format!("Server not found: {}", server_id))?;

    client
        .selection_ranges(&uri, positions)
        .await
        .map_err(|e| e.to_string())
}

// ============================================================================
// Color Provider - Colors in code with picker
// ============================================================================

/// A color in RGBA
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Color {
    pub red: f64,
    pub green: f64,
    pub blue: f64,
    pub alpha: f64,
}

/// A color information in a document
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColorInformation {
    pub range: Range,
    pub color: Color,
}

/// A color presentation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColorPresentation {
    pub label: String,
    pub text_edit: Option<TextEdit>,
    pub additional_text_edits: Option<Vec<TextEdit>>,
}

/// Request document colors
#[tauri::command]
pub async fn lsp_document_colors(
    uri: String,
    server_id: String,
    state: State<'_, LspState>,
) -> Result<Vec<ColorInformation>, String> {
    let client = {
        let clients = state.clients.lock();
        clients.get(&server_id).cloned()
    };

    let client = client.ok_or_else(|| format!("Server not found: {}", server_id))?;

    client
        .document_colors(&uri)
        .await
        .map_err(|e| e.to_string())
}

/// Request color presentations (how to format a color)
#[tauri::command]
pub async fn lsp_color_presentations(
    uri: String,
    color: Color,
    range: Range,
    server_id: String,
    state: State<'_, LspState>,
) -> Result<Vec<ColorPresentation>, String> {
    let client = {
        let clients = state.clients.lock();
        clients.get(&server_id).cloned()
    };

    let client = client.ok_or_else(|| format!("Server not found: {}", server_id))?;

    client
        .color_presentations(&uri, color, range)
        .await
        .map_err(|e| e.to_string())
}

// ============================================================================
// Folding Ranges - Code folding regions
// ============================================================================

/// Folding range kind
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FoldingRangeKind {
    Comment,
    Imports,
    Region,
}

/// A folding range
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FoldingRange {
    pub start_line: u32,
    pub start_character: Option<u32>,
    pub end_line: u32,
    pub end_character: Option<u32>,
    pub kind: Option<String>,
    pub collapsed_text: Option<String>,
}

/// Request folding ranges
#[tauri::command]
pub async fn lsp_folding_ranges(
    uri: String,
    server_id: String,
    state: State<'_, LspState>,
) -> Result<Vec<FoldingRange>, String> {
    let client = {
        let clients = state.clients.lock();
        clients.get(&server_id).cloned()
    };

    let client = client.ok_or_else(|| format!("Server not found: {}", server_id))?;

    client.folding_ranges(&uri).await.map_err(|e| e.to_string())
}

/// Request folding ranges from all providers
#[tauri::command]
pub async fn lsp_multi_folding_ranges(
    uri: String,
    language: String,
    state: State<'_, LspState>,
) -> Result<Vec<FoldingRange>, String> {
    let clients = state.get_clients_for_language(&language);

    if clients.is_empty() {
        return Ok(vec![]);
    }

    let mut all_ranges = Vec::new();
    let mut seen_ranges: HashSet<(u32, u32)> = HashSet::new();

    for client in clients {
        match client.folding_ranges(&uri).await {
            Ok(ranges) => {
                for range in ranges {
                    let key = (range.start_line, range.end_line);
                    if !seen_ranges.contains(&key) {
                        seen_ranges.insert(key);
                        all_ranges.push(range);
                    }
                }
            }
            Err(e) => {
                warn!("Folding ranges failed for {}: {}", client.config.name, e);
            }
        }
    }

    Ok(all_ranges)
}

// ============================================================================
// Linked Editing Ranges - Edit multiple occurrences simultaneously
// ============================================================================

/// Linked editing ranges response
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LinkedEditingRanges {
    pub ranges: Vec<Range>,
    pub word_pattern: Option<String>,
}

/// Request linked editing ranges
#[tauri::command]
pub async fn lsp_linked_editing_ranges(
    uri: String,
    position: Position,
    server_id: String,
    state: State<'_, LspState>,
) -> Result<Option<LinkedEditingRanges>, String> {
    let client = {
        let clients = state.clients.lock();
        clients.get(&server_id).cloned()
    };

    let client = client.ok_or_else(|| format!("Server not found: {}", server_id))?;

    client
        .linked_editing_ranges(&uri, position)
        .await
        .map_err(|e| e.to_string())
}

// ============================================================================
// Inlay Hints - Inline type/parameter hints
// ============================================================================

/// Inlay hint kind
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum InlayHintKind {
    Type = 1,
    Parameter = 2,
}

/// An inlay hint label part
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InlayHintLabelPart {
    pub value: String,
    pub tooltip: Option<String>,
    pub location: Option<Location>,
    pub command: Option<Command>,
}

/// An inlay hint
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InlayHint {
    pub position: Position,
    pub label: serde_json::Value, // String or InlayHintLabelPart[]
    pub kind: Option<u8>,
    pub text_edits: Option<Vec<TextEdit>>,
    pub tooltip: Option<String>,
    pub padding_left: Option<bool>,
    pub padding_right: Option<bool>,
    pub data: Option<serde_json::Value>,
}

/// Request inlay hints for a range
#[tauri::command]
pub async fn lsp_inlay_hints(
    uri: String,
    range: Range,
    server_id: String,
    state: State<'_, LspState>,
) -> Result<Vec<InlayHint>, String> {
    let client = {
        let clients = state.clients.lock();
        clients.get(&server_id).cloned()
    };

    let client = client.ok_or_else(|| format!("Server not found: {}", server_id))?;

    client
        .inlay_hints(&uri, range)
        .await
        .map_err(|e| e.to_string())
}

/// Request inlay hints from all providers
#[tauri::command]
pub async fn lsp_multi_inlay_hints(
    uri: String,
    range: Range,
    language: String,
    state: State<'_, LspState>,
) -> Result<Vec<InlayHint>, String> {
    let clients = state.get_clients_for_language(&language);

    if clients.is_empty() {
        return Ok(vec![]);
    }

    let mut all_hints = Vec::new();

    for client in clients {
        match client.inlay_hints(&uri, range.clone()).await {
            Ok(hints) => {
                all_hints.extend(hints);
            }
            Err(e) => {
                warn!("Inlay hints failed for {}: {}", client.config.name, e);
            }
        }
    }

    // Sort by position
    all_hints.sort_by(|a, b| {
        let line_cmp = a.position.line.cmp(&b.position.line);
        if line_cmp == std::cmp::Ordering::Equal {
            a.position.character.cmp(&b.position.character)
        } else {
            line_cmp
        }
    });

    Ok(all_hints)
}
