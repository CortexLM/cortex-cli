//! LSP Client implementation
//!
//! This module provides a full LSP client that communicates with language servers
//! using the Language Server Protocol over stdio.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command as StdCommand, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicI32, Ordering};
use std::thread;

use anyhow::{Context, Result, anyhow};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use tokio::sync::{mpsc, oneshot};
use tracing::{debug, error, info, warn};

use super::types::*;

const JSON_RPC_VERSION: &str = "2.0";
const CONTENT_LENGTH_HEADER: &str = "Content-Length: ";

/// Message sent to the writer thread
enum OutgoingMessage {
    Request {
        id: i32,
        method: String,
        params: Value,
        response_tx: oneshot::Sender<Result<Value>>,
    },
    Notification {
        method: String,
        params: Value,
    },
    Shutdown,
}

/// Handler for incoming notifications
type NotificationHandler = Box<dyn Fn(String, Value) + Send + Sync>;

/// LSP Client for communicating with a language server
pub struct LspClient {
    id: String,
    name: String,
    pub config: LanguageServerConfig,
    status: Arc<Mutex<ServerStatus>>,
    capabilities: Arc<Mutex<Option<ServerCapabilities>>>,
    next_request_id: AtomicI32,
    outgoing_tx: mpsc::UnboundedSender<OutgoingMessage>,
    pending_requests: Arc<Mutex<HashMap<i32, oneshot::Sender<Result<Value>>>>>,
    notification_handlers: Arc<Mutex<HashMap<String, NotificationHandler>>>,
    process: Arc<Mutex<Option<Child>>>,
    diagnostics_tx: Option<mpsc::UnboundedSender<DiagnosticsEvent>>,
}

impl LspClient {
    /// Create a new LSP client and start the language server process
    pub fn new(
        config: LanguageServerConfig,
        diagnostics_tx: Option<mpsc::UnboundedSender<DiagnosticsEvent>>,
    ) -> Result<Self> {
        let id = config.id.clone();
        let name = config.name.clone();

        info!("Starting language server: {} ({})", name, config.command);

        // Spawn the language server process
        let mut process = crate::process_utils::command(&config.command)
            .args(&config.args)
            .current_dir(&config.root_path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .with_context(|| format!("Failed to spawn language server: {}", config.command))?;

        let stdin = process
            .stdin
            .take()
            .ok_or_else(|| anyhow!("Failed to open stdin"))?;
        let stdout = process
            .stdout
            .take()
            .ok_or_else(|| anyhow!("Failed to open stdout"))?;
        let stderr = process
            .stderr
            .take()
            .ok_or_else(|| anyhow!("Failed to open stderr"))?;

        let (outgoing_tx, outgoing_rx) = mpsc::unbounded_channel();
        let pending_requests: Arc<Mutex<HashMap<i32, oneshot::Sender<Result<Value>>>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let notification_handlers: Arc<Mutex<HashMap<String, NotificationHandler>>> =
            Arc::new(Mutex::new(HashMap::new()));

        let client = Self {
            id: id.clone(),
            name: name.clone(),
            config,
            status: Arc::new(Mutex::new(ServerStatus::Starting)),
            capabilities: Arc::new(Mutex::new(None)),
            next_request_id: AtomicI32::new(1),
            outgoing_tx,
            pending_requests: pending_requests.clone(),
            notification_handlers: notification_handlers.clone(),
            process: Arc::new(Mutex::new(Some(process))),
            diagnostics_tx,
        };

        // Start the writer thread
        let writer_pending = pending_requests.clone();
        thread::spawn(move || {
            Self::writer_thread(stdin, outgoing_rx, writer_pending);
        });

        // Start the reader thread
        let reader_pending = pending_requests;
        let reader_handlers = notification_handlers;
        let server_id = id.clone();
        let diag_tx = client.diagnostics_tx.clone();
        thread::spawn(move || {
            Self::reader_thread(stdout, reader_pending, reader_handlers, server_id, diag_tx);
        });

        // Start stderr reader thread
        let server_name = name;
        thread::spawn(move || {
            Self::stderr_thread(stderr, server_name);
        });

        Ok(client)
    }

    /// Writer thread that sends messages to the language server
    fn writer_thread(
        mut stdin: std::process::ChildStdin,
        mut rx: mpsc::UnboundedReceiver<OutgoingMessage>,
        pending: Arc<Mutex<HashMap<i32, oneshot::Sender<Result<Value>>>>>,
    ) {
        while let Some(msg) = rx.blocking_recv() {
            match msg {
                OutgoingMessage::Request {
                    id,
                    method,
                    params,
                    response_tx,
                } => {
                    let request = json!({
                        "jsonrpc": JSON_RPC_VERSION,
                        "id": id,
                        "method": method,
                        "params": params,
                    });

                    pending.lock().insert(id, response_tx);

                    if let Err(e) = Self::write_message(&mut stdin, &request) {
                        error!("Failed to write request: {}", e);
                        if let Some(tx) = pending.lock().remove(&id) {
                            let _ = tx.send(Err(anyhow!("Failed to send request: {}", e)));
                        }
                    }
                }
                OutgoingMessage::Notification { method, params } => {
                    let notification = json!({
                        "jsonrpc": JSON_RPC_VERSION,
                        "method": method,
                        "params": params,
                    });

                    if let Err(e) = Self::write_message(&mut stdin, &notification) {
                        error!("Failed to write notification: {}", e);
                    }
                }
                OutgoingMessage::Shutdown => {
                    debug!("Writer thread shutting down");
                    break;
                }
            }
        }
    }

    /// Write a JSON-RPC message to the output stream
    fn write_message(writer: &mut impl Write, message: &Value) -> Result<()> {
        let content = serde_json::to_string(message)?;
        let header = format!("{}{}\r\n\r\n", CONTENT_LENGTH_HEADER, content.len());

        debug!("Sending LSP message: {}", content);

        writer.write_all(header.as_bytes())?;
        writer.write_all(content.as_bytes())?;
        writer.flush()?;

        Ok(())
    }

    /// Reader thread that receives messages from the language server
    fn reader_thread(
        stdout: std::process::ChildStdout,
        pending: Arc<Mutex<HashMap<i32, oneshot::Sender<Result<Value>>>>>,
        handlers: Arc<Mutex<HashMap<String, NotificationHandler>>>,
        server_id: String,
        diagnostics_tx: Option<mpsc::UnboundedSender<DiagnosticsEvent>>,
    ) {
        let mut reader = BufReader::new(stdout);
        let mut header_buf = String::new();

        loop {
            header_buf.clear();

            // Read headers
            let content_length = match Self::read_headers(&mut reader, &mut header_buf) {
                Ok(len) => len,
                Err(e) => {
                    if e.to_string().contains("EOF") {
                        debug!("Language server closed stdout");
                    } else {
                        error!("Failed to read headers: {}", e);
                    }
                    break;
                }
            };

            // Read content
            let mut content = vec![0u8; content_length];
            if let Err(e) = std::io::Read::read_exact(&mut reader, &mut content) {
                error!("Failed to read content: {}", e);
                break;
            }

            let content_str = match String::from_utf8(content) {
                Ok(s) => s,
                Err(e) => {
                    error!("Invalid UTF-8 in LSP message: {}", e);
                    continue;
                }
            };

            debug!("Received LSP message: {}", content_str);

            // Parse the message
            let message: Value = match serde_json::from_str(&content_str) {
                Ok(v) => v,
                Err(e) => {
                    error!("Failed to parse LSP message: {}", e);
                    continue;
                }
            };

            // Handle the message
            if let Some(id) = message.get("id") {
                // This is a response
                if let Some(id) = id.as_i64() {
                    if let Some(tx) = pending.lock().remove(&(id as i32)) {
                        if let Some(error) = message.get("error") {
                            let error_msg = error
                                .get("message")
                                .and_then(|m| m.as_str())
                                .unwrap_or("Unknown error");
                            let _ = tx.send(Err(anyhow!("{}", error_msg)));
                        } else {
                            let result = message.get("result").cloned().unwrap_or(Value::Null);
                            let _ = tx.send(Ok(result));
                        }
                    }
                }
            } else if let Some(method) = message.get("method").and_then(|m| m.as_str()) {
                // This is a notification
                let params = message.get("params").cloned().unwrap_or(Value::Null);

                // Handle diagnostics specially
                if method == "textDocument/publishDiagnostics" {
                    if let Some(ref tx) = diagnostics_tx {
                        if let Ok(params) =
                            serde_json::from_value::<PublishDiagnosticsParams>(params.clone())
                        {
                            let event = DiagnosticsEvent {
                                server_id: server_id.clone(),
                                uri: params.uri,
                                diagnostics: params
                                    .diagnostics
                                    .into_iter()
                                    .map(convert_diagnostic)
                                    .collect(),
                            };
                            let _ = tx.send(event);
                        }
                    }
                }

                // Call registered handlers
                if let Some(handler) = handlers.lock().get(method) {
                    handler(method.to_string(), params);
                }
            }
        }
    }

    /// Read LSP message headers and return the content length
    fn read_headers(
        reader: &mut BufReader<std::process::ChildStdout>,
        buf: &mut String,
    ) -> Result<usize> {
        let mut content_length: Option<usize> = None;

        loop {
            buf.clear();
            let bytes_read = reader.read_line(buf)?;
            if bytes_read == 0 {
                return Err(anyhow!("EOF while reading headers"));
            }

            let line = buf.trim();
            if line.is_empty() {
                break;
            }

            if let Some(len_str) = line.strip_prefix(CONTENT_LENGTH_HEADER) {
                content_length = Some(len_str.trim().parse()?);
            }
        }

        content_length.ok_or_else(|| anyhow!("Missing Content-Length header"))
    }

    /// Stderr reader thread
    fn stderr_thread(stderr: std::process::ChildStderr, server_name: String) {
        let reader = BufReader::new(stderr);
        for line in reader.lines() {
            match line {
                Ok(line) => {
                    warn!("[{}] stderr: {}", server_name, line);
                }
                Err(e) => {
                    debug!("[{}] stderr closed: {}", server_name, e);
                    break;
                }
            }
        }
    }

    /// Send a request to the language server and wait for a response
    pub async fn request<P: Serialize, R: DeserializeOwned>(
        &self,
        method: &str,
        params: P,
    ) -> Result<R> {
        let id = self.next_request_id.fetch_add(1, Ordering::SeqCst);
        let params = serde_json::to_value(params)?;

        let (response_tx, response_rx) = oneshot::channel();

        self.outgoing_tx
            .send(OutgoingMessage::Request {
                id,
                method: method.to_string(),
                params,
                response_tx,
            })
            .map_err(|_| anyhow!("Failed to send request"))?;

        let result = response_rx
            .await
            .map_err(|_| anyhow!("Request cancelled"))??;
        let response: R = serde_json::from_value(result)?;
        Ok(response)
    }

    /// Send a notification to the language server (no response expected)
    pub fn notify<P: Serialize>(&self, method: &str, params: P) -> Result<()> {
        let params = serde_json::to_value(params)?;

        self.outgoing_tx
            .send(OutgoingMessage::Notification {
                method: method.to_string(),
                params,
            })
            .map_err(|_| anyhow!("Failed to send notification"))?;

        Ok(())
    }

    /// Initialize the language server
    pub async fn initialize(&self) -> Result<()> {
        let params = InitializeParams {
            process_id: Some(std::process::id() as i32),
            root_uri: Some(format!(
                "file://{}",
                self.config.root_path.replace('\\', "/")
            )),
            capabilities: ClientCapabilities::default(),
        };

        let result: InitializeResult = self.request("initialize", params).await?;

        // Store capabilities
        let caps = convert_server_capabilities(&result.capabilities);
        *self.capabilities.lock() = Some(caps);
        *self.status.lock() = ServerStatus::Running;

        // Send initialized notification
        self.notify("initialized", json!({}))?;

        info!("Language server {} initialized successfully", self.name);
        Ok(())
    }

    /// Shutdown the language server
    pub async fn shutdown(&self) -> Result<()> {
        *self.status.lock() = ServerStatus::Stopped;

        // Send shutdown request
        let _: Option<()> = self.request("shutdown", json!(null)).await.ok();

        // Send exit notification
        let _ = self.notify("exit", json!(null));

        // Signal writer thread to stop
        let _ = self.outgoing_tx.send(OutgoingMessage::Shutdown);

        // Kill the process
        if let Some(mut process) = self.process.lock().take() {
            let _ = process.kill();
        }

        info!("Language server {} shut down", self.name);
        Ok(())
    }

    /// Notify that a document was opened
    pub fn did_open(&self, params: DidOpenParams) -> Result<()> {
        self.notify(
            "textDocument/didOpen",
            json!({
                "textDocument": {
                    "uri": format!("file://{}", params.uri.replace('\\', "/")),
                    "languageId": params.language_id,
                    "version": params.version,
                    "text": params.text
                }
            }),
        )
    }

    /// Notify that a document was changed
    pub fn did_change(&self, params: DidChangeParams) -> Result<()> {
        self.notify(
            "textDocument/didChange",
            json!({
                "textDocument": {
                    "uri": format!("file://{}", params.uri.replace('\\', "/")),
                    "version": params.version
                },
                "contentChanges": [{
                    "text": params.text
                }]
            }),
        )
    }

    /// Notify that a document was saved
    pub fn did_save(&self, params: DidSaveParams) -> Result<()> {
        let mut notification = json!({
            "textDocument": {
                "uri": format!("file://{}", params.uri.replace('\\', "/"))
            }
        });

        if let Some(text) = params.text {
            notification["text"] = json!(text);
        }

        self.notify("textDocument/didSave", notification)
    }

    /// Notify that a document was closed
    pub fn did_close(&self, params: DidCloseParams) -> Result<()> {
        self.notify(
            "textDocument/didClose",
            json!({
                "textDocument": {
                    "uri": format!("file://{}", params.uri.replace('\\', "/"))
                }
            }),
        )
    }

    /// Request completions at a position
    pub async fn completion(&self, params: CompletionParams) -> Result<CompletionResult> {
        let lsp_params = json!({
            "textDocument": {
                "uri": format!("file://{}", params.uri.replace('\\', "/"))
            },
            "position": {
                "line": params.position.line,
                "character": params.position.character
            },
            "context": {
                "triggerKind": params.trigger_kind.unwrap_or(1),
                "triggerCharacter": params.trigger_character
            }
        });

        let result: Value = self.request("textDocument/completion", lsp_params).await?;

        // Handle both array and CompletionList responses
        let (items, is_incomplete) = if result.is_array() {
            (result, false)
        } else {
            let items = result.get("items").cloned().unwrap_or(json!([]));
            let is_incomplete = result
                .get("isIncomplete")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            (items, is_incomplete)
        };

        let items: Vec<LspCompletionItem> = serde_json::from_value(items).unwrap_or_default();

        Ok(CompletionResult {
            items: items.into_iter().map(convert_completion_item).collect(),
            is_incomplete,
        })
    }

    /// Request hover information at a position
    pub async fn hover(&self, params: TextDocumentPositionParams) -> Result<Option<HoverInfo>> {
        let lsp_params = json!({
            "textDocument": {
                "uri": format!("file://{}", params.uri.replace('\\', "/"))
            },
            "position": {
                "line": params.position.line,
                "character": params.position.character
            }
        });

        let result: Value = self.request("textDocument/hover", lsp_params).await?;

        if result.is_null() {
            return Ok(None);
        }

        let contents = extract_hover_contents(&result);
        let range = result
            .get("range")
            .and_then(|r| serde_json::from_value(r.clone()).ok())
            .map(convert_range);

        Ok(Some(HoverInfo { contents, range }))
    }

    /// Request definition locations
    pub async fn definition(&self, params: TextDocumentPositionParams) -> Result<DefinitionResult> {
        let lsp_params = json!({
            "textDocument": {
                "uri": format!("file://{}", params.uri.replace('\\', "/"))
            },
            "position": {
                "line": params.position.line,
                "character": params.position.character
            }
        });

        let result: Value = self.request("textDocument/definition", lsp_params).await?;

        let locations = parse_location_response(result);

        Ok(DefinitionResult { locations })
    }

    /// Request reference locations
    pub async fn references(&self, params: TextDocumentPositionParams) -> Result<ReferencesResult> {
        let lsp_params = json!({
            "textDocument": {
                "uri": format!("file://{}", params.uri.replace('\\', "/"))
            },
            "position": {
                "line": params.position.line,
                "character": params.position.character
            },
            "context": {
                "includeDeclaration": true
            }
        });

        let result: Value = self.request("textDocument/references", lsp_params).await?;

        let locations = parse_location_response(result);

        Ok(ReferencesResult { locations })
    }

    /// Request type definition locations
    pub async fn type_definition(
        &self,
        params: TextDocumentPositionParams,
    ) -> Result<TypeDefinitionResult> {
        let lsp_params = json!({
            "textDocument": {
                "uri": format!("file://{}", params.uri.replace('\\', "/"))
            },
            "position": {
                "line": params.position.line,
                "character": params.position.character
            }
        });

        let result: Value = self
            .request("textDocument/typeDefinition", lsp_params)
            .await?;

        let locations = parse_location_response(result);

        Ok(TypeDefinitionResult { locations })
    }

    /// Request implementation locations
    pub async fn implementation(
        &self,
        params: TextDocumentPositionParams,
    ) -> Result<ImplementationResult> {
        let lsp_params = json!({
            "textDocument": {
                "uri": format!("file://{}", params.uri.replace('\\', "/"))
            },
            "position": {
                "line": params.position.line,
                "character": params.position.character
            }
        });

        let result: Value = self
            .request("textDocument/implementation", lsp_params)
            .await?;

        let locations = parse_location_response(result);

        Ok(ImplementationResult { locations })
    }

    /// Request signature help at a position
    pub async fn signature_help(
        &self,
        params: SignatureHelpParams,
    ) -> Result<Option<SignatureHelp>> {
        let lsp_params = json!({
            "textDocument": {
                "uri": format!("file://{}", params.uri.replace('\\', "/"))
            },
            "position": {
                "line": params.position.line,
                "character": params.position.character
            },
            "context": {
                "triggerKind": params.trigger_kind.unwrap_or(1),
                "triggerCharacter": params.trigger_character,
                "isRetrigger": params.is_retrigger.unwrap_or(false)
            }
        });

        let result: Value = self
            .request("textDocument/signatureHelp", lsp_params)
            .await?;

        if result.is_null() {
            return Ok(None);
        }

        let signatures = result
            .get("signatures")
            .and_then(|s| s.as_array())
            .map(|sigs| {
                sigs.iter()
                    .filter_map(|sig| {
                        let label = sig.get("label")?.as_str()?.to_string();
                        let documentation = sig
                            .get("documentation")
                            .and_then(|d| extract_markup_content(d));
                        let parameters =
                            sig.get("parameters")
                                .and_then(|p| p.as_array())
                                .map(|params| {
                                    params
                                        .iter()
                                        .filter_map(|param| {
                                            let label = match param.get("label")? {
                                                Value::String(s) => s.clone(),
                                                Value::Array(arr) if arr.len() >= 2 => {
                                                    // Label can be [start, end] offsets
                                                    format!("[{}, {}]", arr[0], arr[1])
                                                }
                                                _ => return None,
                                            };
                                            let documentation = param
                                                .get("documentation")
                                                .and_then(|d| extract_markup_content(d));
                                            Some(ParameterInformation {
                                                label,
                                                documentation,
                                            })
                                        })
                                        .collect()
                                });
                        let active_parameter = sig
                            .get("activeParameter")
                            .and_then(|v| v.as_u64())
                            .map(|v| v as u32);
                        Some(SignatureInformation {
                            label,
                            documentation,
                            parameters,
                            active_parameter,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        let active_signature = result
            .get("activeSignature")
            .and_then(|v| v.as_u64())
            .map(|v| v as u32);
        let active_parameter = result
            .get("activeParameter")
            .and_then(|v| v.as_u64())
            .map(|v| v as u32);

        Ok(Some(SignatureHelp {
            signatures,
            active_signature,
            active_parameter,
        }))
    }

    /// Rename symbol at position
    pub async fn rename(&self, params: RenameParams) -> Result<WorkspaceEdit> {
        let lsp_params = json!({
            "textDocument": {
                "uri": format!("file://{}", params.uri.replace('\\', "/"))
            },
            "position": {
                "line": params.position.line,
                "character": params.position.character
            },
            "newName": params.new_name
        });

        let result: Value = self.request("textDocument/rename", lsp_params).await?;

        if result.is_null() {
            return Ok(WorkspaceEdit { changes: None });
        }

        let changes = result.get("changes").and_then(|c| {
            c.as_object().map(|obj| {
                obj.iter()
                    .map(|(uri, edits)| {
                        let edits = edits
                            .as_array()
                            .map(|arr| arr.iter().filter_map(parse_text_edit_value).collect())
                            .unwrap_or_default();
                        (uri.clone(), edits)
                    })
                    .collect()
            })
        });

        Ok(WorkspaceEdit { changes })
    }

    /// Request code actions for a range
    pub async fn code_action(&self, params: CodeActionParams) -> Result<CodeActionResult> {
        let diagnostics: Vec<Value> = params
            .diagnostics
            .iter()
            .map(|d| {
                json!({
                    "range": {
                        "start": { "line": d.range.start.line, "character": d.range.start.character },
                        "end": { "line": d.range.end.line, "character": d.range.end.character }
                    },
                    "message": d.message,
                    "severity": d.severity.map(|s| match s {
                        DiagnosticSeverity::Error => 1,
                        DiagnosticSeverity::Warning => 2,
                        DiagnosticSeverity::Information => 3,
                        DiagnosticSeverity::Hint => 4,
                    }),
                    "code": d.code,
                    "source": d.source
                })
            })
            .collect();

        let lsp_params = json!({
            "textDocument": {
                "uri": format!("file://{}", params.uri.replace('\\', "/"))
            },
            "range": {
                "start": { "line": params.range.start.line, "character": params.range.start.character },
                "end": { "line": params.range.end.line, "character": params.range.end.character }
            },
            "context": {
                "diagnostics": diagnostics,
                "only": null,
                "triggerKind": 1
            }
        });

        let result: Value = self.request("textDocument/codeAction", lsp_params).await?;

        if result.is_null() {
            return Ok(CodeActionResult { actions: vec![] });
        }

        let actions = result
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|action| {
                        let title = action.get("title")?.as_str()?.to_string();
                        let kind = action
                            .get("kind")
                            .and_then(|k| k.as_str())
                            .map(String::from);
                        let is_preferred = action.get("isPreferred").and_then(|p| p.as_bool());
                        let diagnostics = action.get("diagnostics").and_then(|d| {
                            d.as_array().map(|arr| {
                                arr.iter()
                                    .filter_map(|diag| parse_diagnostic(diag))
                                    .collect()
                            })
                        });
                        let edit = action.get("edit").and_then(|e| {
                            let changes = e.get("changes").and_then(|c| {
                                c.as_object().map(|obj| {
                                    obj.iter()
                                        .map(|(uri, edits)| {
                                            let edits = edits
                                                .as_array()
                                                .map(|arr| {
                                                    arr.iter()
                                                        .filter_map(parse_text_edit_value)
                                                        .collect()
                                                })
                                                .unwrap_or_default();
                                            (uri.clone(), edits)
                                        })
                                        .collect()
                                })
                            });
                            Some(WorkspaceEdit { changes })
                        });
                        let command = action.get("command").and_then(|c| {
                            let title = c.get("title")?.as_str()?.to_string();
                            let command = c.get("command")?.as_str()?.to_string();
                            let arguments = c
                                .get("arguments")
                                .map(|a| a.as_array().map(|arr| arr.clone()).unwrap_or_default());
                            Some(Command {
                                title,
                                command,
                                arguments,
                            })
                        });

                        Some(CodeAction {
                            title,
                            kind,
                            diagnostics,
                            is_preferred,
                            edit,
                            command,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        Ok(CodeActionResult { actions })
    }

    /// Execute a command (workspace/executeCommand)
    pub async fn execute_command(
        &self,
        command: &str,
        arguments: Option<Vec<Value>>,
    ) -> Result<Value> {
        let lsp_params = json!({
            "command": command,
            "arguments": arguments.unwrap_or_default()
        });

        self.request("workspace/executeCommand", lsp_params).await
    }

    /// Format document
    pub async fn format(&self, params: FormattingParams) -> Result<FormattingResult> {
        let lsp_params = json!({
            "textDocument": {
                "uri": format!("file://{}", params.uri.replace('\\', "/"))
            },
            "options": {
                "tabSize": params.tab_size,
                "insertSpaces": params.insert_spaces
            }
        });

        let result: Value = self.request("textDocument/formatting", lsp_params).await?;

        if result.is_null() {
            return Ok(FormattingResult { edits: vec![] });
        }

        let edits = result
            .as_array()
            .map(|arr| arr.iter().filter_map(parse_text_edit_value).collect())
            .unwrap_or_default();

        Ok(FormattingResult { edits })
    }

    /// Format document range
    pub async fn format_range(&self, params: RangeFormattingParams) -> Result<FormattingResult> {
        let lsp_params = json!({
            "textDocument": {
                "uri": format!("file://{}", params.uri.replace('\\', "/"))
            },
            "range": {
                "start": { "line": params.range.start.line, "character": params.range.start.character },
                "end": { "line": params.range.end.line, "character": params.range.end.character }
            },
            "options": {
                "tabSize": params.tab_size,
                "insertSpaces": params.insert_spaces
            }
        });

        let result: Value = self
            .request("textDocument/rangeFormatting", lsp_params)
            .await?;

        if result.is_null() {
            return Ok(FormattingResult { edits: vec![] });
        }

        let edits = result
            .as_array()
            .map(|arr| arr.iter().filter_map(parse_text_edit_value).collect())
            .unwrap_or_default();

        Ok(FormattingResult { edits })
    }

    /// Request document symbols
    pub async fn document_symbols(&self, uri: &str) -> Result<Vec<Value>> {
        let lsp_params = json!({
            "textDocument": {
                "uri": uri
            }
        });

        let result: Value = self
            .request("textDocument/documentSymbol", lsp_params)
            .await?;

        if result.is_null() {
            return Ok(vec![]);
        }

        // Handle both DocumentSymbol[] and SymbolInformation[] responses
        match result {
            Value::Array(arr) => {
                // Convert to our internal format
                let symbols: Vec<Value> = arr
                    .into_iter()
                    .map(|sym| convert_symbol_response(sym))
                    .collect();
                Ok(symbols)
            }
            _ => Ok(vec![]),
        }
    }

    /// Request code lenses for a document
    pub async fn code_lens(&self, uri: &str) -> Result<Vec<CodeLens>> {
        let lsp_params = json!({
            "textDocument": {
                "uri": uri
            }
        });

        let result: Value = self.request("textDocument/codeLens", lsp_params).await?;

        if result.is_null() {
            return Ok(vec![]);
        }

        let lenses = result
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|lens| {
                        let range = lens.get("range")?;
                        let lsp_range: LspRange = serde_json::from_value(range.clone()).ok()?;
                        let command = lens.get("command").and_then(|c| {
                            let title = c.get("title")?.as_str()?.to_string();
                            let cmd = c.get("command")?.as_str()?.to_string();
                            let arguments = c.get("arguments").cloned();
                            Some(Command {
                                title,
                                command: cmd,
                                arguments: arguments.and_then(|a| a.as_array().cloned()),
                            })
                        });
                        let data = lens.get("data").cloned();
                        Some(CodeLens {
                            range: convert_range(lsp_range),
                            command,
                            data,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        Ok(lenses)
    }

    /// Resolve a code lens (fill in command if not present)
    pub async fn code_lens_resolve(&self, lens: CodeLens) -> Result<CodeLens> {
        let lsp_params = json!({
            "range": {
                "start": { "line": lens.range.start.line, "character": lens.range.start.character },
                "end": { "line": lens.range.end.line, "character": lens.range.end.character }
            },
            "command": lens.command.as_ref().map(|c| json!({
                "title": c.title,
                "command": c.command,
                "arguments": c.arguments
            })),
            "data": lens.data
        });

        let result: Value = self.request("codeLens/resolve", lsp_params).await?;

        if result.is_null() {
            return Ok(lens);
        }

        let range = result
            .get("range")
            .and_then(|r| {
                let lsp_range: LspRange = serde_json::from_value(r.clone()).ok()?;
                Some(convert_range(lsp_range))
            })
            .unwrap_or(lens.range.clone());

        let command = result.get("command").and_then(|c| {
            let title = c.get("title")?.as_str()?.to_string();
            let cmd = c.get("command")?.as_str()?.to_string();
            let arguments = c.get("arguments").cloned();
            Some(Command {
                title,
                command: cmd,
                arguments: arguments.and_then(|a| a.as_array().cloned()),
            })
        });

        let data = result.get("data").cloned();

        Ok(CodeLens {
            range,
            command,
            data,
        })
    }

    /// Request semantic tokens for a document (full)
    pub async fn semantic_tokens_full(&self, uri: &str) -> Result<SemanticTokensResult> {
        let lsp_params = json!({
            "textDocument": {
                "uri": uri
            }
        });

        let result: Value = self
            .request("textDocument/semanticTokens/full", lsp_params)
            .await?;

        if result.is_null() {
            return Ok(SemanticTokensResult {
                data: vec![],
                result_id: None,
            });
        }

        let data = result
            .get("data")
            .and_then(|d| d.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_u64().map(|n| n as u32))
                    .collect()
            })
            .unwrap_or_default();

        let result_id = result
            .get("resultId")
            .and_then(|r| r.as_str())
            .map(String::from);

        Ok(SemanticTokensResult { data, result_id })
    }

    /// Get server ID
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Get server name
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Get server status
    pub fn status(&self) -> ServerStatus {
        self.status.lock().clone()
    }

    /// Get server capabilities
    pub fn capabilities(&self) -> Option<ServerCapabilities> {
        self.capabilities.lock().clone()
    }

    /// Get server info
    pub fn info(&self) -> ServerInfo {
        ServerInfo {
            id: self.id.clone(),
            name: self.name.clone(),
            status: self.status(),
            capabilities: self.capabilities(),
        }
    }

    // ========================================================================
    // Additional LSP Methods for full VS Code parity
    // ========================================================================

    /// Request document highlights (occurrences of symbol at position)
    pub async fn document_highlights(
        &self,
        uri: &str,
        position: Position,
    ) -> Result<Vec<super::commands::DocumentHighlight>> {
        let lsp_params = json!({
            "textDocument": { "uri": uri },
            "position": { "line": position.line, "character": position.character }
        });

        let result: Value = self
            .request("textDocument/documentHighlight", lsp_params)
            .await?;

        if result.is_null() {
            return Ok(vec![]);
        }

        let highlights = result
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|h| {
                        let range = h.get("range")?;
                        let lsp_range: LspRange = serde_json::from_value(range.clone()).ok()?;
                        let kind = h.get("kind").and_then(|k| k.as_u64()).map(|k| k as u8);
                        Some(super::commands::DocumentHighlight {
                            range: convert_range(lsp_range),
                            kind,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        Ok(highlights)
    }

    /// Request document links
    pub async fn document_links(&self, uri: &str) -> Result<Vec<super::commands::DocumentLink>> {
        let lsp_params = json!({
            "textDocument": { "uri": uri }
        });

        let result: Value = self
            .request("textDocument/documentLink", lsp_params)
            .await?;

        if result.is_null() {
            return Ok(vec![]);
        }

        let links = result
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|l| {
                        let range = l.get("range")?;
                        let lsp_range: LspRange = serde_json::from_value(range.clone()).ok()?;
                        let target = l.get("target").and_then(|t| t.as_str()).map(String::from);
                        let tooltip = l.get("tooltip").and_then(|t| t.as_str()).map(String::from);
                        let data = l.get("data").cloned();
                        Some(super::commands::DocumentLink {
                            range: convert_range(lsp_range),
                            target,
                            tooltip,
                            data,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        Ok(links)
    }

    /// Request selection ranges (smart selection)
    pub async fn selection_ranges(
        &self,
        uri: &str,
        positions: Vec<Position>,
    ) -> Result<Vec<super::commands::SelectionRange>> {
        let lsp_positions: Vec<Value> = positions
            .iter()
            .map(|p| json!({ "line": p.line, "character": p.character }))
            .collect();

        let lsp_params = json!({
            "textDocument": { "uri": uri },
            "positions": lsp_positions
        });

        let result: Value = self
            .request("textDocument/selectionRange", lsp_params)
            .await?;

        if result.is_null() {
            return Ok(vec![]);
        }

        fn parse_selection_range(value: &Value) -> Option<super::commands::SelectionRange> {
            let range = value.get("range")?;
            let lsp_range: LspRange = serde_json::from_value(range.clone()).ok()?;
            let parent = value
                .get("parent")
                .and_then(|p| parse_selection_range(p).map(Box::new));
            Some(super::commands::SelectionRange {
                range: convert_range(lsp_range),
                parent,
            })
        }

        let ranges = result
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|r| parse_selection_range(r))
                    .collect()
            })
            .unwrap_or_default();

        Ok(ranges)
    }

    /// Request document colors
    pub async fn document_colors(
        &self,
        uri: &str,
    ) -> Result<Vec<super::commands::ColorInformation>> {
        let lsp_params = json!({
            "textDocument": { "uri": uri }
        });

        let result: Value = self
            .request("textDocument/documentColor", lsp_params)
            .await?;

        if result.is_null() {
            return Ok(vec![]);
        }

        let colors = result
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|c| {
                        let range = c.get("range")?;
                        let lsp_range: LspRange = serde_json::from_value(range.clone()).ok()?;
                        let color = c.get("color")?;
                        Some(super::commands::ColorInformation {
                            range: convert_range(lsp_range),
                            color: super::commands::Color {
                                red: color.get("red")?.as_f64()?,
                                green: color.get("green")?.as_f64()?,
                                blue: color.get("blue")?.as_f64()?,
                                alpha: color.get("alpha")?.as_f64()?,
                            },
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        Ok(colors)
    }

    /// Request color presentations
    pub async fn color_presentations(
        &self,
        uri: &str,
        color: super::commands::Color,
        range: Range,
    ) -> Result<Vec<super::commands::ColorPresentation>> {
        let lsp_params = json!({
            "textDocument": { "uri": uri },
            "color": {
                "red": color.red,
                "green": color.green,
                "blue": color.blue,
                "alpha": color.alpha
            },
            "range": {
                "start": { "line": range.start.line, "character": range.start.character },
                "end": { "line": range.end.line, "character": range.end.character }
            }
        });

        let result: Value = self
            .request("textDocument/colorPresentation", lsp_params)
            .await?;

        if result.is_null() {
            return Ok(vec![]);
        }

        let presentations = result
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|p| {
                        let label = p.get("label")?.as_str()?.to_string();
                        let text_edit = p.get("textEdit").and_then(|te| parse_text_edit_value(te));
                        let additional_text_edits =
                            p.get("additionalTextEdits").and_then(|edits| {
                                edits.as_array().map(|arr| {
                                    arr.iter()
                                        .filter_map(|e| parse_text_edit_value(e))
                                        .collect()
                                })
                            });
                        Some(super::commands::ColorPresentation {
                            label,
                            text_edit,
                            additional_text_edits,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        Ok(presentations)
    }

    /// Request folding ranges
    pub async fn folding_ranges(&self, uri: &str) -> Result<Vec<super::commands::FoldingRange>> {
        let lsp_params = json!({
            "textDocument": { "uri": uri }
        });

        let result: Value = self
            .request("textDocument/foldingRange", lsp_params)
            .await?;

        if result.is_null() {
            return Ok(vec![]);
        }

        let ranges = result
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|r| {
                        let start_line = r.get("startLine")?.as_u64()? as u32;
                        let end_line = r.get("endLine")?.as_u64()? as u32;
                        let start_character = r
                            .get("startCharacter")
                            .and_then(|c| c.as_u64())
                            .map(|c| c as u32);
                        let end_character = r
                            .get("endCharacter")
                            .and_then(|c| c.as_u64())
                            .map(|c| c as u32);
                        let kind = r.get("kind").and_then(|k| k.as_str()).map(String::from);
                        let collapsed_text = r
                            .get("collapsedText")
                            .and_then(|t| t.as_str())
                            .map(String::from);
                        Some(super::commands::FoldingRange {
                            start_line,
                            start_character,
                            end_line,
                            end_character,
                            kind,
                            collapsed_text,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        Ok(ranges)
    }

    /// Request linked editing ranges
    pub async fn linked_editing_ranges(
        &self,
        uri: &str,
        position: Position,
    ) -> Result<Option<super::commands::LinkedEditingRanges>> {
        let lsp_params = json!({
            "textDocument": { "uri": uri },
            "position": { "line": position.line, "character": position.character }
        });

        let result: Value = self
            .request("textDocument/linkedEditingRange", lsp_params)
            .await?;

        if result.is_null() {
            return Ok(None);
        }

        let ranges = result.get("ranges").and_then(|r| r.as_array()).map(|arr| {
            arr.iter()
                .filter_map(|r| {
                    let lsp_range: LspRange = serde_json::from_value(r.clone()).ok()?;
                    Some(convert_range(lsp_range))
                })
                .collect()
        });

        let word_pattern = result
            .get("wordPattern")
            .and_then(|w| w.as_str())
            .map(String::from);

        if let Some(ranges) = ranges {
            Ok(Some(super::commands::LinkedEditingRanges {
                ranges,
                word_pattern,
            }))
        } else {
            Ok(None)
        }
    }

    /// Request inlay hints
    pub async fn inlay_hints(
        &self,
        uri: &str,
        range: Range,
    ) -> Result<Vec<super::commands::InlayHint>> {
        let lsp_params = json!({
            "textDocument": { "uri": uri },
            "range": {
                "start": { "line": range.start.line, "character": range.start.character },
                "end": { "line": range.end.line, "character": range.end.character }
            }
        });

        let result: Value = self.request("textDocument/inlayHint", lsp_params).await?;

        if result.is_null() {
            return Ok(vec![]);
        }

        let hints = result
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|h| {
                        let position = h.get("position")?;
                        let pos = Position {
                            line: position.get("line")?.as_u64()? as u32,
                            character: position.get("character")?.as_u64()? as u32,
                        };
                        let label = h.get("label")?.clone();
                        let kind = h.get("kind").and_then(|k| k.as_u64()).map(|k| k as u8);
                        let tooltip = h.get("tooltip").and_then(|t| {
                            if t.is_string() {
                                t.as_str().map(String::from)
                            } else {
                                t.get("value").and_then(|v| v.as_str()).map(String::from)
                            }
                        });
                        let padding_left = h.get("paddingLeft").and_then(|p| p.as_bool());
                        let padding_right = h.get("paddingRight").and_then(|p| p.as_bool());
                        let text_edits = h.get("textEdits").and_then(|edits| {
                            edits.as_array().map(|arr| {
                                arr.iter()
                                    .filter_map(|e| parse_text_edit_value(e))
                                    .collect()
                            })
                        });
                        let data = h.get("data").cloned();

                        Some(super::commands::InlayHint {
                            position: pos,
                            label,
                            kind,
                            text_edits,
                            tooltip,
                            padding_left,
                            padding_right,
                            data,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        Ok(hints)
    }
}

impl Drop for LspClient {
    fn drop(&mut self) {
        let _ = self.outgoing_tx.send(OutgoingMessage::Shutdown);
        if let Some(mut process) = self.process.lock().take() {
            let _ = process.kill();
        }
    }
}

// LSP types for parsing responses

#[derive(Debug, Serialize, Deserialize)]
struct InitializeParams {
    #[serde(skip_serializing_if = "Option::is_none")]
    process_id: Option<i32>,
    #[serde(rename = "rootUri", skip_serializing_if = "Option::is_none")]
    root_uri: Option<String>,
    capabilities: ClientCapabilities,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct ClientCapabilities {
    #[serde(rename = "textDocument")]
    text_document: Option<TextDocumentClientCapabilities>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct TextDocumentClientCapabilities {
    completion: Option<CompletionClientCapabilities>,
    hover: Option<HoverClientCapabilities>,
    #[serde(rename = "synchronization")]
    sync: Option<SynchronizationCapabilities>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct CompletionClientCapabilities {
    #[serde(rename = "completionItem")]
    completion_item: Option<CompletionItemCapabilities>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct CompletionItemCapabilities {
    #[serde(rename = "snippetSupport")]
    snippet_support: Option<bool>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct HoverClientCapabilities {
    #[serde(rename = "contentFormat")]
    content_format: Option<Vec<String>>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct SynchronizationCapabilities {
    #[serde(rename = "didSave")]
    did_save: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct InitializeResult {
    capabilities: LspServerCapabilities,
}

#[derive(Debug, Default, Deserialize)]
struct LspServerCapabilities {
    #[serde(rename = "completionProvider")]
    completion_provider: Option<Value>,
    #[serde(rename = "hoverProvider")]
    hover_provider: Option<Value>,
    #[serde(rename = "definitionProvider")]
    definition_provider: Option<Value>,
    #[serde(rename = "referencesProvider")]
    references_provider: Option<Value>,
    #[serde(rename = "documentFormattingProvider")]
    document_formatting_provider: Option<Value>,
    #[serde(rename = "documentRangeFormattingProvider")]
    document_range_formatting_provider: Option<Value>,
    #[serde(rename = "renameProvider")]
    rename_provider: Option<Value>,
    #[serde(rename = "codeActionProvider")]
    code_action_provider: Option<Value>,
    #[serde(rename = "signatureHelpProvider")]
    signature_help_provider: Option<Value>,
}

#[derive(Debug, Deserialize)]
struct PublishDiagnosticsParams {
    uri: String,
    diagnostics: Vec<LspDiagnostic>,
}

#[derive(Debug, Deserialize)]
struct LspDiagnostic {
    range: LspRange,
    severity: Option<u8>,
    code: Option<Value>,
    source: Option<String>,
    message: String,
    #[serde(rename = "relatedInformation")]
    related_information: Option<Vec<LspDiagnosticRelatedInfo>>,
}

#[derive(Debug, Deserialize)]
struct LspDiagnosticRelatedInfo {
    location: LspLocation,
    message: String,
}

#[derive(Debug, Deserialize)]
struct LspLocation {
    uri: String,
    range: LspRange,
}

#[derive(Debug, Deserialize)]
struct LspRange {
    start: LspPosition,
    end: LspPosition,
}

#[derive(Debug, Deserialize)]
struct LspPosition {
    line: u32,
    character: u32,
}

#[derive(Debug, Deserialize)]
struct LspCompletionItem {
    label: String,
    kind: Option<u8>,
    detail: Option<String>,
    documentation: Option<Value>,
    #[serde(rename = "insertText")]
    insert_text: Option<String>,
    #[serde(rename = "insertTextFormat")]
    insert_text_format: Option<u8>,
    #[serde(rename = "textEdit")]
    text_edit: Option<Value>,
    #[serde(rename = "additionalTextEdits")]
    additional_text_edits: Option<Vec<Value>>,
    #[serde(rename = "sortText")]
    sort_text: Option<String>,
    #[serde(rename = "filterText")]
    filter_text: Option<String>,
}

// Conversion functions

fn convert_server_capabilities(caps: &LspServerCapabilities) -> ServerCapabilities {
    ServerCapabilities {
        completion: caps.completion_provider.is_some(),
        hover: is_capability_enabled(&caps.hover_provider),
        definition: is_capability_enabled(&caps.definition_provider),
        references: is_capability_enabled(&caps.references_provider),
        diagnostics: true, // Always enabled via publishDiagnostics
        document_formatting: is_capability_enabled(&caps.document_formatting_provider),
        document_range_formatting: is_capability_enabled(&caps.document_range_formatting_provider),
        rename: is_capability_enabled(&caps.rename_provider),
        code_action: is_capability_enabled(&caps.code_action_provider),
        signature_help: caps.signature_help_provider.is_some(),
    }
}

fn is_capability_enabled(cap: &Option<Value>) -> bool {
    match cap {
        Some(Value::Bool(b)) => *b,
        Some(Value::Object(_)) => true,
        _ => false,
    }
}

fn convert_diagnostic(diag: LspDiagnostic) -> Diagnostic {
    Diagnostic {
        range: convert_range(diag.range),
        severity: diag.severity.map(|s| match s {
            1 => DiagnosticSeverity::Error,
            2 => DiagnosticSeverity::Warning,
            3 => DiagnosticSeverity::Information,
            4 => DiagnosticSeverity::Hint,
            _ => DiagnosticSeverity::Information,
        }),
        code: diag.code.map(|c| match c {
            Value::String(s) => s,
            Value::Number(n) => n.to_string(),
            _ => c.to_string(),
        }),
        source: diag.source,
        message: diag.message,
        related_information: diag.related_information.map(|infos| {
            infos
                .into_iter()
                .map(|info| DiagnosticRelatedInfo {
                    location: convert_location(info.location),
                    message: info.message,
                })
                .collect()
        }),
    }
}

fn convert_range(range: LspRange) -> Range {
    Range {
        start: Position {
            line: range.start.line,
            character: range.start.character,
        },
        end: Position {
            line: range.end.line,
            character: range.end.character,
        },
    }
}

fn convert_location(loc: LspLocation) -> Location {
    Location {
        uri: loc.uri,
        range: convert_range(loc.range),
    }
}

fn convert_completion_item(item: LspCompletionItem) -> CompletionItem {
    CompletionItem {
        label: item.label,
        kind: item.kind.and_then(|k| {
            Some(match k {
                1 => CompletionItemKind::Text,
                2 => CompletionItemKind::Method,
                3 => CompletionItemKind::Function,
                4 => CompletionItemKind::Constructor,
                5 => CompletionItemKind::Field,
                6 => CompletionItemKind::Variable,
                7 => CompletionItemKind::Class,
                8 => CompletionItemKind::Interface,
                9 => CompletionItemKind::Module,
                10 => CompletionItemKind::Property,
                11 => CompletionItemKind::Unit,
                12 => CompletionItemKind::Value,
                13 => CompletionItemKind::Enum,
                14 => CompletionItemKind::Keyword,
                15 => CompletionItemKind::Snippet,
                16 => CompletionItemKind::Color,
                17 => CompletionItemKind::File,
                18 => CompletionItemKind::Reference,
                19 => CompletionItemKind::Folder,
                20 => CompletionItemKind::EnumMember,
                21 => CompletionItemKind::Constant,
                22 => CompletionItemKind::Struct,
                23 => CompletionItemKind::Event,
                24 => CompletionItemKind::Operator,
                25 => CompletionItemKind::TypeParameter,
                _ => return None,
            })
        }),
        detail: item.detail,
        documentation: item.documentation.map(extract_documentation),
        insert_text: item.insert_text,
        insert_text_format: item.insert_text_format,
        text_edit: item.text_edit.and_then(parse_text_edit),
        additional_text_edits: item
            .additional_text_edits
            .map(|edits| edits.into_iter().filter_map(parse_text_edit).collect()),
        sort_text: item.sort_text,
        filter_text: item.filter_text,
    }
}

fn extract_documentation(doc: Value) -> String {
    match doc {
        Value::String(s) => s,
        Value::Object(obj) => obj
            .get("value")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        _ => String::new(),
    }
}

fn extract_hover_contents(hover: &Value) -> String {
    let contents = hover.get("contents");

    match contents {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(arr)) => arr
            .iter()
            .filter_map(|v| match v {
                Value::String(s) => Some(s.clone()),
                Value::Object(obj) => obj.get("value").and_then(|v| v.as_str()).map(String::from),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n\n"),
        Some(Value::Object(obj)) => obj
            .get("value")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        _ => String::new(),
    }
}

fn parse_text_edit(value: Value) -> Option<TextEdit> {
    parse_text_edit_value(&value)
}

fn parse_text_edit_value(value: &Value) -> Option<TextEdit> {
    let range = value.get("range")?;
    let new_text = value.get("newText")?.as_str()?.to_string();

    let lsp_range: LspRange = serde_json::from_value(range.clone()).ok()?;

    Some(TextEdit {
        range: convert_range(lsp_range),
        new_text,
    })
}

fn extract_markup_content(content: &Value) -> Option<String> {
    match content {
        Value::String(s) => Some(s.clone()),
        Value::Object(obj) => obj.get("value").and_then(|v| v.as_str()).map(String::from),
        _ => None,
    }
}

fn parse_diagnostic(value: &Value) -> Option<Diagnostic> {
    let range = value.get("range")?;
    let lsp_range: LspRange = serde_json::from_value(range.clone()).ok()?;

    let message = value.get("message")?.as_str()?.to_string();
    let severity = value
        .get("severity")
        .and_then(|s| s.as_u64())
        .map(|s| match s {
            1 => DiagnosticSeverity::Error,
            2 => DiagnosticSeverity::Warning,
            3 => DiagnosticSeverity::Information,
            4 => DiagnosticSeverity::Hint,
            _ => DiagnosticSeverity::Information,
        });
    let code = value.get("code").map(|c| match c {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => c.to_string(),
    });
    let source = value
        .get("source")
        .and_then(|s| s.as_str())
        .map(String::from);

    Some(Diagnostic {
        range: convert_range(lsp_range),
        severity,
        code,
        source,
        message,
        related_information: None,
    })
}

fn parse_location_response(result: Value) -> Vec<Location> {
    if result.is_null() {
        return Vec::new();
    }

    if result.is_array() {
        // Array of locations
        result
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|loc| {
                        let uri = loc.get("uri")?.as_str()?.to_string();
                        let range: LspRange =
                            serde_json::from_value(loc.get("range")?.clone()).ok()?;
                        Some(Location {
                            uri,
                            range: convert_range(range),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default()
    } else if result.is_object() {
        // Single location
        let uri = result.get("uri").and_then(|u| u.as_str());
        let range = result.get("range");

        if let (Some(uri), Some(range)) = (uri, range) {
            if let Ok(lsp_range) = serde_json::from_value::<LspRange>(range.clone()) {
                return vec![Location {
                    uri: uri.to_string(),
                    range: convert_range(lsp_range),
                }];
            }
        }
        Vec::new()
    } else {
        Vec::new()
    }
}

/// Convert LSP symbol response to our internal format
/// Handles both DocumentSymbol and SymbolInformation formats
fn convert_symbol_response(sym: Value) -> Value {
    // Check if this is a DocumentSymbol (has 'children' or 'selectionRange')
    // or SymbolInformation (has 'location')
    if sym.get("location").is_some() {
        // SymbolInformation format - convert to DocumentSymbol-like format
        let name = sym
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let kind = sym.get("kind").and_then(|v| v.as_u64()).unwrap_or(1) as u8;
        let location = sym.get("location").cloned().unwrap_or(json!({}));
        let range = location.get("range").cloned().unwrap_or(json!({
            "start": { "line": 0, "character": 0 },
            "end": { "line": 0, "character": 0 }
        }));
        let container_name = sym
            .get("containerName")
            .and_then(|v| v.as_str())
            .map(String::from);

        json!({
            "name": name,
            "kind": kind,
            "range": range.clone(),
            "selectionRange": range,
            "detail": container_name,
            "children": []
        })
    } else {
        // DocumentSymbol format - already in the right shape, just ensure children are converted
        let mut result = sym.clone();

        if let Some(children) = sym.get("children").and_then(|c| c.as_array()) {
            let converted_children: Vec<Value> = children
                .iter()
                .cloned()
                .map(convert_symbol_response)
                .collect();
            result["children"] = json!(converted_children);
        } else {
            result["children"] = json!([]);
        }

        result
    }
}
