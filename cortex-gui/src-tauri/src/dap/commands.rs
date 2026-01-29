//! Tauri commands for the debugger
//!
//! This module exposes the DAP functionality as Tauri commands that can be
//! invoked from the frontend.

use std::collections::HashMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};
use tokio::sync::{RwLock, mpsc};

use super::protocol::{
    CompletionItem, DataBreakpoint, DataBreakpointAccessType, DataBreakpointInfoResponse,
    DisassembledInstruction, ExceptionFilterOptions, ExceptionInfoResponse, GotoTarget,
    InstructionBreakpoint, Module, ModulesResponse, ReadMemoryResponse, Scope,
    SetExpressionResponse, Source, SourceResponse, StackFrame, StepInTarget, Thread, Variable,
    WriteMemoryResponse,
};
use super::{DebugSession, DebugSessionConfig, DebugSessionEvent, DebugSessionState};

/// Global state for managing debug sessions
pub struct DebuggerState {
    /// Active debug sessions by ID
    sessions: RwLock<HashMap<String, Arc<RwLock<DebugSession>>>>,
    /// Event channel for broadcasting debug events
    event_tx: RwLock<Option<mpsc::UnboundedSender<DebugSessionEvent>>>,
}

impl DebuggerState {
    pub fn new() -> Self {
        Self {
            sessions: RwLock::new(HashMap::new()),
            event_tx: RwLock::new(None),
        }
    }

    /// Stop all debug sessions synchronously (for cleanup on exit)
    pub fn stop_all_sessions(&self) {
        // Use blocking to wait for the async lock
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build();

        if let Ok(rt) = rt {
            rt.block_on(async {
                let mut sessions = self.sessions.write().await;
                for (session_id, session) in sessions.drain() {
                    let session_guard = session.write().await;
                    if let Err(e) = session_guard.stop(true).await {
                        tracing::warn!("Failed to stop debug session {}: {}", session_id, e);
                    } else {
                        tracing::info!("Debug session {} stopped", session_id);
                    }
                }
            });
        }
    }
}

impl Default for DebuggerState {
    fn default() -> Self {
        Self::new()
    }
}

// ============== Request/Response types for commands ==============

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BreakpointLocation {
    pub path: String,
    pub line: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub condition: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionBreakpoint {
    pub id: Option<i64>,
    pub path: String,
    pub line: i64,
    pub verified: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DebugSessionInfo {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub type_: String,
    pub state: DebugSessionState,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvaluateResult {
    pub result: String,
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub type_: Option<String>,
    pub variables_reference: i64,
}

// ============== Tauri Commands ==============

/// Start a new debug session
#[tauri::command]
pub async fn debug_start_session(
    app: AppHandle,
    state: State<'_, DebuggerState>,
    config: DebugSessionConfig,
) -> Result<DebugSessionInfo, String> {
    let session_id = config.id.clone();
    let session_name = config.name.clone();
    let session_type = config.type_.clone();

    // Create event channel
    let (event_tx, mut event_rx) = mpsc::unbounded_channel::<DebugSessionEvent>();

    // Store event sender
    *state.event_tx.write().await = Some(event_tx.clone());

    // Forward events to frontend
    let app_clone = app.clone();
    let session_id_clone = session_id.clone();
    tokio::spawn(async move {
        while let Some(event) = event_rx.recv().await {
            // Emit event to frontend
            let _ = app_clone.emit(&format!("debug:event:{}", session_id_clone), &event);
            let _ = app_clone.emit("debug:event", &event);
        }
    });

    // Create the debug session
    let mut session = DebugSession::new(config, event_tx)
        .await
        .map_err(|e| format!("Failed to create debug session: {}", e))?;

    // Start the session
    session
        .start()
        .await
        .map_err(|e| format!("Failed to start debug session: {}", e))?;

    let current_state = session.state().await;
    let session = Arc::new(RwLock::new(session));

    // Store the session
    state
        .sessions
        .write()
        .await
        .insert(session_id.clone(), session.clone());

    // Start event processing loop
    let session_clone = session.clone();
    tokio::spawn(async move {
        let mut session = session_clone.write().await;
        session.process_events().await;
    });

    Ok(DebugSessionInfo {
        id: session_id,
        name: session_name,
        type_: session_type,
        state: current_state,
    })
}

/// Stop a debug session
#[tauri::command]
pub async fn debug_stop_session(
    state: State<'_, DebuggerState>,
    session_id: String,
    terminate_debuggee: bool,
) -> Result<(), String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;

    let session = session.read().await;
    session
        .stop(terminate_debuggee)
        .await
        .map_err(|e| format!("Failed to stop session: {}", e))?;

    drop(session);
    drop(sessions);

    // Remove the session
    state.sessions.write().await.remove(&session_id);

    Ok(())
}

/// Get all active debug sessions
#[tauri::command]
pub async fn debug_get_sessions(
    state: State<'_, DebuggerState>,
) -> Result<Vec<DebugSessionInfo>, String> {
    let sessions = state.sessions.read().await;
    let mut result = Vec::new();

    for (id, session) in sessions.iter() {
        let session = session.read().await;
        result.push(DebugSessionInfo {
            id: id.clone(),
            name: session.config.name.clone(),
            type_: session.config.type_.clone(),
            state: session.state().await,
        });
    }

    Ok(result)
}

/// Get session state
#[tauri::command]
pub async fn debug_get_session_state(
    state: State<'_, DebuggerState>,
    session_id: String,
) -> Result<DebugSessionState, String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;

    let session = session.read().await;
    Ok(session.state().await)
}

/// Set breakpoints for a file
#[tauri::command]
pub async fn debug_set_breakpoints(
    state: State<'_, DebuggerState>,
    session_id: String,
    path: String,
    breakpoints: Vec<BreakpointLocation>,
) -> Result<Vec<SessionBreakpoint>, String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;

    let session = session.read().await;

    let lines: Vec<i64> = breakpoints.iter().map(|bp| bp.line).collect();
    let conditions: Vec<Option<String>> =
        breakpoints.iter().map(|bp| bp.condition.clone()).collect();

    let result = session
        .set_breakpoints(&path, lines, Some(conditions))
        .await
        .map_err(|e| format!("Failed to set breakpoints: {}", e))?;

    Ok(result
        .into_iter()
        .map(|bp| SessionBreakpoint {
            id: bp.id,
            path: bp.path,
            line: bp.line,
            verified: bp.verified,
            message: bp.message,
        })
        .collect())
}

/// Set function breakpoints
#[tauri::command]
pub async fn debug_set_function_breakpoints(
    state: State<'_, DebuggerState>,
    session_id: String,
    function_names: Vec<String>,
    conditions: Option<Vec<Option<String>>>,
) -> Result<Vec<SessionBreakpoint>, String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;

    let session = session.read().await;

    let result = session
        .set_function_breakpoints(function_names, conditions)
        .await
        .map_err(|e| format!("Failed to set function breakpoints: {}", e))?;

    Ok(result
        .into_iter()
        .map(|bp| SessionBreakpoint {
            id: bp.id,
            path: bp.path,
            line: bp.line,
            verified: bp.verified,
            message: bp.message,
        })
        .collect())
}

/// Toggle a breakpoint at a specific line
#[tauri::command]
pub async fn debug_toggle_breakpoint(
    state: State<'_, DebuggerState>,
    session_id: String,
    path: String,
    line: i64,
) -> Result<Vec<SessionBreakpoint>, String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;

    let session = session.read().await;
    let result = session
        .toggle_breakpoint(&path, line)
        .await
        .map_err(|e| format!("Failed to toggle breakpoint: {}", e))?;

    Ok(result
        .into_iter()
        .map(|bp| SessionBreakpoint {
            id: bp.id,
            path: bp.path,
            line: bp.line,
            verified: bp.verified,
            message: bp.message,
        })
        .collect())
}

/// Get all breakpoints for a session
#[tauri::command]
pub async fn debug_get_breakpoints(
    state: State<'_, DebuggerState>,
    session_id: String,
) -> Result<HashMap<String, Vec<SessionBreakpoint>>, String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;

    let session = session.read().await;
    let breakpoints = session.breakpoints().await;

    Ok(breakpoints
        .into_iter()
        .map(|(path, bps)| {
            (
                path,
                bps.into_iter()
                    .map(|bp| SessionBreakpoint {
                        id: bp.id,
                        path: bp.path,
                        line: bp.line,
                        verified: bp.verified,
                        message: bp.message,
                    })
                    .collect(),
            )
        })
        .collect())
}

/// Continue execution
#[tauri::command]
pub async fn debug_continue(
    state: State<'_, DebuggerState>,
    session_id: String,
) -> Result<(), String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;

    let session = session.read().await;
    session
        .continue_()
        .await
        .map_err(|e| format!("Failed to continue: {}", e))
}

/// Pause execution
#[tauri::command]
pub async fn debug_pause(
    state: State<'_, DebuggerState>,
    session_id: String,
) -> Result<(), String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;

    let session = session.read().await;
    session
        .pause()
        .await
        .map_err(|e| format!("Failed to pause: {}", e))
}

/// Step over (next line)
#[tauri::command]
pub async fn debug_step_over(
    state: State<'_, DebuggerState>,
    session_id: String,
) -> Result<(), String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;

    let session = session.read().await;
    session
        .step_over()
        .await
        .map_err(|e| format!("Failed to step over: {}", e))
}

/// Step into function
#[tauri::command]
pub async fn debug_step_into(
    state: State<'_, DebuggerState>,
    session_id: String,
) -> Result<(), String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;

    let session = session.read().await;
    session
        .step_into()
        .await
        .map_err(|e| format!("Failed to step into: {}", e))
}

/// Step out of function
#[tauri::command]
pub async fn debug_step_out(
    state: State<'_, DebuggerState>,
    session_id: String,
) -> Result<(), String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;

    let session = session.read().await;
    session
        .step_out()
        .await
        .map_err(|e| format!("Failed to step out: {}", e))
}

/// Step back (reverse debugging)
#[tauri::command]
pub async fn debug_step_back(
    state: State<'_, DebuggerState>,
    session_id: String,
) -> Result<(), String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;

    let session = session.read().await;
    session
        .step_back()
        .await
        .map_err(|e| format!("Failed to step back: {}", e))
}

/// Reverse continue (reverse debugging)
#[tauri::command]
pub async fn debug_reverse_continue(
    state: State<'_, DebuggerState>,
    session_id: String,
) -> Result<(), String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;

    let session = session.read().await;
    session
        .reverse_continue()
        .await
        .map_err(|e| format!("Failed to reverse continue: {}", e))
}

/// Restart the debug session
#[tauri::command]
pub async fn debug_restart(
    state: State<'_, DebuggerState>,
    session_id: String,
) -> Result<(), String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;

    let mut session = session.write().await;
    session
        .restart()
        .await
        .map_err(|e| format!("Failed to restart: {}", e))
}

/// Get threads
#[tauri::command]
pub async fn debug_get_threads(
    state: State<'_, DebuggerState>,
    session_id: String,
) -> Result<Vec<Thread>, String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;

    let session = session.read().await;
    Ok(session.threads().await)
}

/// Get stack trace for a thread
#[tauri::command]
pub async fn debug_get_stack_trace(
    state: State<'_, DebuggerState>,
    session_id: String,
    thread_id: i64,
) -> Result<Vec<StackFrame>, String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;

    let session = session.read().await;
    Ok(session.stack_frames(thread_id).await)
}

/// Get scopes for a stack frame
#[tauri::command]
pub async fn debug_get_scopes(
    state: State<'_, DebuggerState>,
    session_id: String,
    frame_id: i64,
) -> Result<Vec<Scope>, String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;

    let session = session.read().await;
    session
        .get_scopes(frame_id)
        .await
        .map_err(|e| format!("Failed to get scopes: {}", e))
}

/// Get variables for current frame
#[tauri::command]
pub async fn debug_get_variables(
    state: State<'_, DebuggerState>,
    session_id: String,
) -> Result<Vec<Variable>, String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;

    let session = session.read().await;
    session
        .get_variables()
        .await
        .map_err(|e| format!("Failed to get variables: {}", e))
}

/// Expand a variable (get children)
#[tauri::command]
pub async fn debug_expand_variable(
    state: State<'_, DebuggerState>,
    session_id: String,
    variables_reference: i64,
) -> Result<Vec<Variable>, String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;

    let session = session.read().await;
    session
        .expand_variable(variables_reference)
        .await
        .map_err(|e| format!("Failed to expand variable: {}", e))
}

/// Expand a variable with paging support (get children with start/count)
#[tauri::command]
pub async fn debug_expand_variable_paged(
    state: State<'_, DebuggerState>,
    session_id: String,
    variables_reference: i64,
    start: Option<i64>,
    count: Option<i64>,
) -> Result<Vec<Variable>, String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;

    let session = session.read().await;
    session
        .expand_variable_paged(variables_reference, start, count)
        .await
        .map_err(|e| format!("Failed to expand variable: {}", e))
}

/// Evaluate an expression
#[tauri::command]
pub async fn debug_evaluate(
    state: State<'_, DebuggerState>,
    session_id: String,
    expression: String,
    context: Option<String>,
) -> Result<EvaluateResult, String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;

    let session = session.read().await;
    let result = session
        .evaluate(&expression, context.as_deref())
        .await
        .map_err(|e| format!("Failed to evaluate: {}", e))?;

    Ok(EvaluateResult {
        result: result.result,
        type_: result.type_,
        variables_reference: result.variables_reference,
    })
}

/// Result of setting a variable's value
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetVariableResult {
    /// The new value of the variable
    pub value: String,
    /// The type of the new value
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub type_: Option<String>,
    /// If variablesReference is > 0, the new value is structured
    pub variables_reference: i64,
}

/// Set the value of a variable
#[tauri::command]
pub async fn debug_set_variable(
    state: State<'_, DebuggerState>,
    session_id: String,
    variables_reference: i64,
    name: String,
    value: String,
) -> Result<SetVariableResult, String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;

    let session = session.read().await;
    let result = session
        .set_variable(variables_reference, &name, &value)
        .await
        .map_err(|e| format!("Failed to set variable: {}", e))?;

    Ok(SetVariableResult {
        value: result.value,
        type_: result.type_,
        variables_reference: result.variables_reference.unwrap_or(0),
    })
}

/// Set active thread
#[tauri::command]
pub async fn debug_set_active_thread(
    state: State<'_, DebuggerState>,
    session_id: String,
    thread_id: i64,
) -> Result<(), String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;

    let session = session.read().await;
    session.set_active_thread(thread_id).await;
    Ok(())
}

/// Set active frame
#[tauri::command]
pub async fn debug_set_active_frame(
    state: State<'_, DebuggerState>,
    session_id: String,
    frame_id: i64,
) -> Result<(), String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;

    let session = session.read().await;
    session.set_active_frame(frame_id).await;
    Ok(())
}

/// Get active thread ID
#[tauri::command]
pub async fn debug_get_active_thread(
    state: State<'_, DebuggerState>,
    session_id: String,
) -> Result<Option<i64>, String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;

    let session = session.read().await;
    Ok(session.active_thread_id().await)
}

/// Get active frame ID
#[tauri::command]
pub async fn debug_get_active_frame(
    state: State<'_, DebuggerState>,
    session_id: String,
) -> Result<Option<i64>, String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;

    let session = session.read().await;
    Ok(session.active_frame_id().await)
}

/// Get adapter capabilities for a debug session
#[tauri::command]
pub async fn debug_get_capabilities(
    state: State<'_, DebuggerState>,
    session_id: String,
) -> Result<serde_json::Value, String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;

    let session = session.read().await;
    let capabilities = session.capabilities().await;

    // Return the capabilities as JSON, or an empty object if none
    Ok(serde_json::to_value(&capabilities).unwrap_or_default())
}

// ============== New DAP Commands ==============

/// Disassemble code at a memory reference
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DisassembleResult {
    pub instructions: Vec<DisassembledInstruction>,
}

#[tauri::command]
pub async fn debug_disassemble(
    state: State<'_, DebuggerState>,
    session_id: String,
    memory_reference: String,
    offset: Option<i64>,
    instruction_offset: Option<i64>,
    instruction_count: i64,
    resolve_symbols: Option<bool>,
) -> Result<DisassembleResult, String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;

    let session = session.read().await;
    let result = session
        .disassemble(
            &memory_reference,
            offset,
            instruction_offset,
            instruction_count,
            resolve_symbols,
        )
        .await
        .map_err(|e| format!("Failed to disassemble: {}", e))?;

    Ok(DisassembleResult {
        instructions: result.instructions,
    })
}

/// Read memory from the debuggee
#[tauri::command]
pub async fn debug_read_memory(
    state: State<'_, DebuggerState>,
    session_id: String,
    memory_reference: String,
    offset: Option<i64>,
    count: i64,
) -> Result<ReadMemoryResponse, String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;

    let session = session.read().await;
    session
        .read_memory(&memory_reference, offset, count)
        .await
        .map_err(|e| format!("Failed to read memory: {}", e))
}

/// Write memory to the debuggee
#[tauri::command]
pub async fn debug_write_memory(
    state: State<'_, DebuggerState>,
    session_id: String,
    memory_reference: String,
    offset: Option<i64>,
    data: String,
    allow_partial: Option<bool>,
) -> Result<WriteMemoryResponse, String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;

    let session = session.read().await;
    session
        .write_memory(&memory_reference, offset, &data, allow_partial)
        .await
        .map_err(|e| format!("Failed to write memory: {}", e))
}

/// Step to next instruction (instruction-level stepping)
#[tauri::command]
pub async fn debug_step_instruction(
    state: State<'_, DebuggerState>,
    session_id: String,
) -> Result<(), String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;

    let session = session.read().await;
    session
        .step_instruction()
        .await
        .map_err(|e| format!("Failed to step instruction: {}", e))
}

/// Set instruction breakpoints
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstructionBreakpointInput {
    pub instruction_reference: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offset: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub condition: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hit_condition: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstructionBreakpointResult {
    pub breakpoints: Vec<SessionBreakpoint>,
}

#[tauri::command]
pub async fn debug_set_instruction_breakpoint(
    state: State<'_, DebuggerState>,
    session_id: String,
    breakpoints: Vec<InstructionBreakpointInput>,
) -> Result<InstructionBreakpointResult, String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;

    let session = session.read().await;

    let instruction_breakpoints: Vec<InstructionBreakpoint> = breakpoints
        .into_iter()
        .map(|bp| InstructionBreakpoint {
            instruction_reference: bp.instruction_reference,
            offset: bp.offset,
            condition: bp.condition,
            hit_condition: bp.hit_condition,
        })
        .collect();

    let result = session
        .set_instruction_breakpoints(instruction_breakpoints)
        .await
        .map_err(|e| format!("Failed to set instruction breakpoints: {}", e))?;

    Ok(InstructionBreakpointResult {
        breakpoints: result
            .into_iter()
            .map(|bp| SessionBreakpoint {
                id: bp.id,
                path: bp.instruction_reference.unwrap_or_default(),
                line: bp.line.unwrap_or(0),
                verified: bp.verified,
                message: bp.message,
            })
            .collect(),
    })
}

/// Remove instruction breakpoints (by setting an empty list)
#[tauri::command]
pub async fn debug_remove_instruction_breakpoint(
    state: State<'_, DebuggerState>,
    session_id: String,
    instruction_references: Vec<String>,
) -> Result<(), String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;

    let session = session.read().await;

    // To remove specific breakpoints, we get the current list, filter out the ones to remove,
    // and set the remaining ones. However, DAP doesn't support removing individual instruction
    // breakpoints - you have to set all of them at once. For now, we'll just clear all if
    // an empty list is passed, or this command can be used to set the remaining breakpoints.
    // The frontend should maintain the list and pass the remaining breakpoints.

    // If instruction_references is empty, this effectively removes all instruction breakpoints
    let breakpoints: Vec<InstructionBreakpoint> = instruction_references
        .into_iter()
        .map(|ir| InstructionBreakpoint {
            instruction_reference: ir,
            offset: None,
            condition: None,
            hit_condition: None,
        })
        .collect();

    session
        .set_instruction_breakpoints(breakpoints)
        .await
        .map_err(|e| format!("Failed to remove instruction breakpoints: {}", e))?;

    Ok(())
}

/// Set data breakpoints (watchpoints)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DataBreakpointInput {
    pub data_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub access_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub condition: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hit_condition: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DataBreakpointResult {
    pub breakpoints: Vec<SessionBreakpoint>,
}

#[tauri::command]
pub async fn debug_set_data_breakpoints(
    state: State<'_, DebuggerState>,
    session_id: String,
    breakpoints: Vec<DataBreakpointInput>,
) -> Result<DataBreakpointResult, String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;

    let session = session.read().await;

    let data_breakpoints: Vec<DataBreakpoint> = breakpoints
        .into_iter()
        .map(|bp| DataBreakpoint {
            data_id: bp.data_id,
            access_type: bp.access_type.map(|at| match at.to_lowercase().as_str() {
                "read" => DataBreakpointAccessType::Read,
                "write" => DataBreakpointAccessType::Write,
                _ => DataBreakpointAccessType::ReadWrite,
            }),
            condition: bp.condition,
            hit_condition: bp.hit_condition,
        })
        .collect();

    let result = session
        .set_data_breakpoints(data_breakpoints)
        .await
        .map_err(|e| format!("Failed to set data breakpoints: {}", e))?;

    Ok(DataBreakpointResult {
        breakpoints: result
            .into_iter()
            .map(|bp| SessionBreakpoint {
                id: bp.id,
                path: "[data]".to_string(),
                line: bp.line.unwrap_or(0),
                verified: bp.verified,
                message: bp.message,
            })
            .collect(),
    })
}

/// Set exception breakpoints
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExceptionFilterOptionInput {
    pub filter_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub condition: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExceptionBreakpointResult {
    pub breakpoints: Option<Vec<SessionBreakpoint>>,
}

#[tauri::command]
pub async fn debug_set_exception_breakpoints(
    state: State<'_, DebuggerState>,
    session_id: String,
    filters: Vec<String>,
    filter_options: Option<Vec<ExceptionFilterOptionInput>>,
) -> Result<ExceptionBreakpointResult, String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;

    let session = session.read().await;

    let exception_filter_options: Option<Vec<ExceptionFilterOptions>> =
        filter_options.map(|opts| {
            opts.into_iter()
                .map(|opt| ExceptionFilterOptions {
                    filter_id: opt.filter_id,
                    condition: opt.condition,
                })
                .collect()
        });

    let result = session
        .set_exception_breakpoints(filters, exception_filter_options, None)
        .await
        .map_err(|e| format!("Failed to set exception breakpoints: {}", e))?;

    Ok(ExceptionBreakpointResult {
        breakpoints: result.map(|bps| {
            bps.into_iter()
                .map(|bp| SessionBreakpoint {
                    id: bp.id,
                    path: "[exception]".to_string(),
                    line: bp.line.unwrap_or(0),
                    verified: bp.verified,
                    message: bp.message,
                })
                .collect()
        }),
    })
}

/// Get completions for debug console input
#[tauri::command]
pub async fn debug_completions(
    state: State<'_, DebuggerState>,
    session_id: String,
    text: String,
    column: i64,
    line: Option<i64>,
) -> Result<Vec<CompletionItem>, String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;

    let session = session.read().await;

    // Check if debug adapter supports completions
    let capabilities = session.capabilities().await;
    if let Some(caps) = &capabilities {
        if !caps.supports_completions_request.unwrap_or(false) {
            // Debug adapter doesn't support completions, return empty list
            return Ok(vec![]);
        }
    }

    let result = session
        .completions(&text, column, line)
        .await
        .map_err(|e| format!("Failed to get completions: {}", e))?;

    Ok(result.targets)
}

// ============================================================================
// Additional VS Code DAP Features for 100% Parity
// ============================================================================

/// Restart execution from a specific stack frame
#[tauri::command]
pub async fn debug_restart_frame(
    state: State<'_, DebuggerState>,
    session_id: String,
    frame_id: i64,
) -> Result<(), String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;
    let session = session.read().await;
    session
        .restart_frame(frame_id)
        .await
        .map_err(|e| e.to_string())
}

/// Get possible goto targets for a source location
#[tauri::command]
pub async fn debug_goto_targets(
    state: State<'_, DebuggerState>,
    session_id: String,
    source_path: String,
    line: i64,
    column: Option<i64>,
) -> Result<Vec<GotoTarget>, String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;
    let session = session.read().await;
    session
        .goto_targets(&source_path, line, column)
        .await
        .map_err(|e| e.to_string())
}

/// Jump to a specific goto target
#[tauri::command]
pub async fn debug_goto(
    state: State<'_, DebuggerState>,
    session_id: String,
    thread_id: i64,
    target_id: i64,
) -> Result<(), String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;
    let session = session.read().await;
    session
        .goto(thread_id, target_id)
        .await
        .map_err(|e| e.to_string())
}

/// Get possible step-in targets for the current position
#[tauri::command]
pub async fn debug_step_in_targets(
    state: State<'_, DebuggerState>,
    session_id: String,
    frame_id: i64,
) -> Result<Vec<StepInTarget>, String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;
    let session = session.read().await;
    session
        .step_in_targets(frame_id)
        .await
        .map_err(|e| e.to_string())
}

/// Step into a specific target (when multiple step-in targets exist)
#[tauri::command]
pub async fn debug_step_in_target(
    state: State<'_, DebuggerState>,
    session_id: String,
    thread_id: i64,
    target_id: i64,
) -> Result<(), String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;
    let session = session.read().await;
    session
        .step_in_target(thread_id, target_id)
        .await
        .map_err(|e| e.to_string())
}

/// Terminate specific threads
#[tauri::command]
pub async fn debug_terminate_threads(
    state: State<'_, DebuggerState>,
    session_id: String,
    thread_ids: Vec<i64>,
) -> Result<(), String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;
    let session = session.read().await;
    session
        .terminate_threads(thread_ids)
        .await
        .map_err(|e| e.to_string())
}

/// Set an expression value
#[tauri::command]
pub async fn debug_set_expression(
    state: State<'_, DebuggerState>,
    session_id: String,
    expression: String,
    value: String,
    frame_id: Option<i64>,
) -> Result<SetExpressionResponse, String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;
    let session = session.read().await;
    session
        .set_expression(&expression, &value, frame_id)
        .await
        .map_err(|e| e.to_string())
}

/// Cancel a pending request
#[tauri::command]
pub async fn debug_cancel_request(
    state: State<'_, DebuggerState>,
    session_id: String,
    request_id: Option<i64>,
    progress_id: Option<String>,
) -> Result<(), String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;
    let session = session.read().await;
    session
        .cancel_request(request_id, progress_id)
        .await
        .map_err(|e| e.to_string())
}

/// Get loaded sources
#[tauri::command]
pub async fn debug_loaded_sources(
    state: State<'_, DebuggerState>,
    session_id: String,
) -> Result<Vec<Source>, String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;
    let session = session.read().await;
    session.loaded_sources().await.map_err(|e| e.to_string())
}

/// Get source content for a source reference (for sources without a path)
#[tauri::command]
pub async fn debug_source(
    state: State<'_, DebuggerState>,
    session_id: String,
    source_reference: i64,
    source_path: Option<String>,
) -> Result<SourceResponse, String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;
    let session = session.read().await;
    session
        .source(source_reference, source_path.as_deref())
        .await
        .map_err(|e| e.to_string())
}

/// Get exception info for the current exception
#[tauri::command]
pub async fn debug_exception_info(
    state: State<'_, DebuggerState>,
    session_id: String,
    thread_id: i64,
) -> Result<ExceptionInfoResponse, String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;
    let session = session.read().await;
    session
        .exception_info(thread_id)
        .await
        .map_err(|e| e.to_string())
}

/// Get data breakpoint info for a variable (check if data breakpoint can be set)
#[tauri::command]
pub async fn debug_data_breakpoint_info(
    state: State<'_, DebuggerState>,
    session_id: String,
    variables_reference: Option<i64>,
    name: String,
    frame_id: Option<i64>,
) -> Result<DataBreakpointInfoResponse, String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;
    let session = session.read().await;
    session
        .data_breakpoint_info(variables_reference, &name, frame_id)
        .await
        .map_err(|e| e.to_string())
}

/// Get modules loaded by the debuggee
#[tauri::command]
pub async fn debug_modules(
    state: State<'_, DebuggerState>,
    session_id: String,
    start: Option<i64>,
    count: Option<i64>,
) -> Result<ModulesResponse, String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;
    let session = session.read().await;
    session
        .modules(start, count)
        .await
        .map_err(|e| e.to_string())
}

/// Terminate a debug session (alias for stop with terminate_debuggee=true)
#[tauri::command]
pub async fn debug_terminate(
    state: State<'_, DebuggerState>,
    session_id: String,
) -> Result<(), String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;

    let session = session.read().await;
    session
        .stop(true) // terminate_debuggee = true
        .await
        .map_err(|e| format!("Failed to terminate session: {}", e))?;

    drop(session);
    drop(sessions);

    // Remove the session
    state.sessions.write().await.remove(&session_id);

    Ok(())
}

/// Disconnect from a debug session without terminating the debuggee
#[tauri::command]
pub async fn debug_disconnect(
    state: State<'_, DebuggerState>,
    session_id: String,
) -> Result<(), String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;

    let session = session.read().await;
    session
        .stop(false) // terminate_debuggee = false
        .await
        .map_err(|e| format!("Failed to disconnect session: {}", e))?;

    drop(session);
    drop(sessions);

    // Remove the session
    state.sessions.write().await.remove(&session_id);

    Ok(())
}

/// Step into a specific target (for multi-target step into)
#[tauri::command]
pub async fn debug_step_into_target(
    state: State<'_, DebuggerState>,
    session_id: String,
    thread_id: i64,
    target_id: i64,
) -> Result<(), String> {
    let sessions = state.sessions.read().await;
    let session = sessions
        .get(&session_id)
        .ok_or_else(|| format!("Session not found: {}", session_id))?;

    let session = session.read().await;
    session
        .step_in_target(thread_id, target_id)
        .await
        .map_err(|e| format!("Failed to step into target: {}", e))
}
