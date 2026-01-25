//! Sub-Agent Orchestration System

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, State};
use thiserror::Error;
use tokio::sync::{Mutex as TokioMutex, mpsc};
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum AgentError {
    #[error("Agent not found: {0}")]
    AgentNotFound(String),
    #[error("Task not found: {0}")]
    TaskNotFound(String),
    #[error("Agent busy: {0}")]
    AgentBusy(String),
    #[error("Task cancelled: {0}")]
    TaskCancelled(String),
    #[error("Max concurrent: {0}")]
    MaxConcurrentReached(usize),
    #[error("Invalid type: {0}")]
    InvalidAgentType(String),
    #[error("Internal: {0}")]
    Internal(String),
}

impl Serialize for AgentError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentStreamChunk {
    pub stream_id: String,
    pub agent_id: String,
    pub task_id: String,
    pub content: String,
    pub is_final: bool,
    pub sequence: u32,
}

impl AgentStreamChunk {
    pub fn new(
        stream_id: &str,
        agent_id: &str,
        task_id: &str,
        content: &str,
        sequence: u32,
    ) -> Self {
        Self {
            stream_id: stream_id.into(),
            agent_id: agent_id.into(),
            task_id: task_id.into(),
            content: content.into(),
            is_final: false,
            sequence,
        }
    }
    pub fn finalize(mut self) -> Self {
        self.is_final = true;
        self
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AgentStatus {
    Idle,
    Running,
    Completed,
    Failed,
    Cancelled,
}
impl Default for AgentStatus {
    fn default() -> Self {
        Self::Idle
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AgentType {
    Custom,
    Code,
    Research,
    Test,
    Review,
}
impl Default for AgentType {
    fn default() -> Self {
        Self::Custom
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubAgent {
    pub id: String,
    pub name: String,
    pub description: String,
    pub system_prompt: String,
    pub model: String,
    pub status: AgentStatus,
    pub parent_id: Option<String>,
    pub agent_type: AgentType,
    pub created_at: i64,
    pub last_active_at: Option<i64>,
    pub tasks_completed: u32,
    pub tasks_failed: u32,
}

impl SubAgent {
    pub fn new(
        name: &str,
        desc: &str,
        prompt: &str,
        model: &str,
        at: AgentType,
        parent: Option<&str>,
    ) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            name: name.into(),
            description: desc.into(),
            system_prompt: prompt.into(),
            model: model.into(),
            status: AgentStatus::Idle,
            parent_id: parent.map(Into::into),
            agent_type: at,
            created_at: ts(),
            last_active_at: None,
            tasks_completed: 0,
            tasks_failed: 0,
        }
    }
    pub fn code_agent(m: &str, p: Option<&str>) -> Self {
        Self::new(
            "CodeAgent",
            "Code gen",
            "Code expert",
            m,
            AgentType::Code,
            p,
        )
    }
    pub fn research_agent(m: &str, p: Option<&str>) -> Self {
        Self::new(
            "ResearchAgent",
            "Research",
            "Research expert",
            m,
            AgentType::Research,
            p,
        )
    }
    pub fn test_agent(m: &str, p: Option<&str>) -> Self {
        Self::new("TestAgent", "Testing", "Test expert", m, AgentType::Test, p)
    }
    pub fn review_agent(m: &str, p: Option<&str>) -> Self {
        Self::new(
            "ReviewAgent",
            "Review",
            "Review expert",
            m,
            AgentType::Review,
            p,
        )
    }
    pub fn set_status(&mut self, s: AgentStatus) {
        self.status = s;
        self.last_active_at = Some(ts());
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentTask {
    pub id: String,
    pub agent_id: String,
    pub prompt: String,
    pub context: Vec<String>,
    pub result: Option<String>,
    pub status: AgentStatus,
    pub started_at: Option<i64>,
    pub completed_at: Option<i64>,
    pub error: Option<String>,
    pub priority: u32,
}

impl AgentTask {
    pub fn new(aid: &str, prompt: &str, ctx: Vec<String>) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            agent_id: aid.into(),
            prompt: prompt.into(),
            context: ctx,
            result: None,
            status: AgentStatus::Idle,
            started_at: None,
            completed_at: None,
            error: None,
            priority: 0,
        }
    }
    pub fn start(&mut self) {
        self.status = AgentStatus::Running;
        self.started_at = Some(ts());
    }
    pub fn complete(&mut self, r: String) {
        self.status = AgentStatus::Completed;
        self.result = Some(r);
        self.completed_at = Some(ts());
    }
    pub fn fail(&mut self, e: String) {
        self.status = AgentStatus::Failed;
        self.error = Some(e);
        self.completed_at = Some(ts());
    }
    pub fn cancel(&mut self) {
        self.status = AgentStatus::Cancelled;
        self.completed_at = Some(ts());
    }
}

pub struct AgentOrchestrator {
    agents: HashMap<String, SubAgent>,
    tasks: HashMap<String, AgentTask>,
    running: HashMap<String, tokio::sync::watch::Sender<bool>>,
    max: usize,
    hist: Vec<AgentTask>,
}

impl AgentOrchestrator {
    pub fn new(max: usize) -> Self {
        Self {
            agents: HashMap::new(),
            tasks: HashMap::new(),
            running: HashMap::new(),
            max,
            hist: Vec::new(),
        }
    }

    pub fn spawn_agent(
        &mut self,
        name: &str,
        prompt: &str,
        model: &str,
        parent: Option<&str>,
    ) -> Result<String, AgentError> {
        if self
            .agents
            .values()
            .filter(|a| a.status == AgentStatus::Running)
            .count()
            >= self.max
        {
            return Err(AgentError::MaxConcurrentReached(self.max));
        }
        let a = SubAgent::new(
            name,
            &format!("Custom: {}", name),
            prompt,
            model,
            AgentType::Custom,
            parent,
        );
        let id = a.id.clone();
        self.agents.insert(id.clone(), a);
        Ok(id)
    }

    pub fn spawn_specialized_agent(
        &mut self,
        at: AgentType,
        model: Option<&str>,
        parent: Option<&str>,
    ) -> Result<String, AgentError> {
        if self
            .agents
            .values()
            .filter(|a| a.status == AgentStatus::Running)
            .count()
            >= self.max
        {
            return Err(AgentError::MaxConcurrentReached(self.max));
        }
        let m = model.unwrap_or("gpt-4");
        let a = match at {
            AgentType::Code => SubAgent::code_agent(m, parent),
            AgentType::Research => SubAgent::research_agent(m, parent),
            AgentType::Test => SubAgent::test_agent(m, parent),
            AgentType::Review => SubAgent::review_agent(m, parent),
            AgentType::Custom => {
                return Err(AgentError::InvalidAgentType("Use spawn_agent".into()));
            }
        };
        let id = a.id.clone();
        self.agents.insert(id.clone(), a);
        Ok(id)
    }

    pub async fn run_task(
        &mut self,
        aid: &str,
        prompt: &str,
        ctx: Vec<String>,
        tx: mpsc::Sender<AgentStreamChunk>,
    ) -> Result<String, AgentError> {
        let agent = self
            .agents
            .get_mut(aid)
            .ok_or_else(|| AgentError::AgentNotFound(aid.into()))?;
        if agent.status == AgentStatus::Running {
            return Err(AgentError::AgentBusy(aid.into()));
        }
        let mut task = AgentTask::new(aid, prompt, ctx);
        let tid = task.id.clone();
        agent.set_status(AgentStatus::Running);
        task.start();
        let (ctx, mut crx) = tokio::sync::watch::channel(false);
        self.running.insert(tid.clone(), ctx);
        self.tasks.insert(tid.clone(), task);
        let (a, t, s, p) = (
            aid.to_string(),
            tid.clone(),
            Uuid::new_v4().to_string(),
            prompt.to_string(),
        );
        let r = tokio::spawn(async move {
            let mut seq = 0u32;
            let mut acc = String::new();
            for part in ["Processing...\n", "Done\n"] {
                if *crx.borrow() {
                    return Err(AgentError::TaskCancelled(t.clone()));
                }
                acc.push_str(part);
                if tx
                    .send(AgentStreamChunk::new(&s, &a, &t, part, seq))
                    .await
                    .is_err()
                {
                    return Err(AgentError::Internal("Send fail".into()));
                }
                seq += 1;
                tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;
            }
            let _ = tx
                .send(AgentStreamChunk::new(&s, &a, &t, "", seq).finalize())
                .await;
            Ok(acc)
        })
        .await
        .map_err(|e| AgentError::Internal(e.to_string()))?;
        self.running.remove(&tid);
        match r {
            Ok(c) => {
                if let Some(t) = self.tasks.get_mut(&tid) {
                    t.complete(c);
                }
                if let Some(a) = self.agents.get_mut(aid) {
                    a.set_status(AgentStatus::Idle);
                    a.tasks_completed += 1;
                }
                Ok(tid)
            }
            Err(e) => {
                if let Some(t) = self.tasks.get_mut(&tid) {
                    t.fail(e.to_string());
                }
                if let Some(a) = self.agents.get_mut(aid) {
                    a.set_status(AgentStatus::Idle);
                    a.tasks_failed += 1;
                }
                Err(e)
            }
        }
    }

    pub fn cancel_task(&mut self, tid: &str) -> Result<(), AgentError> {
        if let Some(tx) = self.running.get(tid) {
            let _ = tx.send(true);
        }
        if let Some(t) = self.tasks.get_mut(tid) {
            t.cancel();
            if let Some(a) = self.agents.get_mut(&t.agent_id) {
                a.set_status(AgentStatus::Idle);
            }
            self.running.remove(tid);
            Ok(())
        } else {
            Err(AgentError::TaskNotFound(tid.into()))
        }
    }

    pub fn get_agent(&self, id: &str) -> Option<&SubAgent> {
        self.agents.get(id)
    }
    pub fn list_agents(&self) -> Vec<&SubAgent> {
        self.agents.values().collect()
    }
    pub fn list_agents_by_status(&self, s: AgentStatus) -> Vec<&SubAgent> {
        self.agents.values().filter(|a| a.status == s).collect()
    }
    pub fn get_task(&self, id: &str) -> Option<&AgentTask> {
        self.tasks.get(id)
    }
    pub fn list_tasks(&self, aid: Option<&str>) -> Vec<&AgentTask> {
        match aid {
            Some(a) => self.tasks.values().filter(|t| t.agent_id == a).collect(),
            None => self.tasks.values().collect(),
        }
    }
    pub fn list_tasks_by_status(&self, s: AgentStatus) -> Vec<&AgentTask> {
        self.tasks.values().filter(|t| t.status == s).collect()
    }
    pub fn remove_agent(&mut self, id: &str) -> Result<SubAgent, AgentError> {
        if let Some(a) = self.agents.get(id) {
            if a.status == AgentStatus::Running {
                return Err(AgentError::AgentBusy(id.into()));
            }
        }
        self.agents
            .remove(id)
            .ok_or_else(|| AgentError::AgentNotFound(id.into()))
    }
    pub fn get_stats(&self) -> OrchestratorStats {
        OrchestratorStats {
            total_agents: self.agents.len(),
            running_agents: self
                .agents
                .values()
                .filter(|a| a.status == AgentStatus::Running)
                .count(),
            idle_agents: self
                .agents
                .values()
                .filter(|a| a.status == AgentStatus::Idle)
                .count(),
            total_tasks: self.tasks.len(),
            running_tasks: self
                .tasks
                .values()
                .filter(|t| t.status == AgentStatus::Running)
                .count(),
            completed_tasks: self
                .tasks
                .values()
                .filter(|t| t.status == AgentStatus::Completed)
                .count(),
            failed_tasks: self
                .tasks
                .values()
                .filter(|t| t.status == AgentStatus::Failed)
                .count(),
            history_size: self.hist.len(),
            max_concurrent: self.max,
        }
    }
    pub fn get_task_history(&self) -> &[AgentTask] {
        &self.hist
    }
    pub fn archive_completed_tasks(&mut self) {
        let ids: Vec<_> = self
            .tasks
            .iter()
            .filter(|(_, t)| {
                matches!(
                    t.status,
                    AgentStatus::Completed | AgentStatus::Failed | AgentStatus::Cancelled
                )
            })
            .map(|(id, _)| id.clone())
            .collect();
        for id in ids {
            if let Some(t) = self.tasks.remove(&id) {
                self.hist.push(t);
                if self.hist.len() > 100 {
                    self.hist.remove(0);
                }
            }
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrchestratorStats {
    pub total_agents: usize,
    pub running_agents: usize,
    pub idle_agents: usize,
    pub total_tasks: usize,
    pub running_tasks: usize,
    pub completed_tasks: usize,
    pub failed_tasks: usize,
    pub history_size: usize,
    pub max_concurrent: usize,
}

#[derive(Clone)]
pub struct AgentState(pub Arc<TokioMutex<AgentOrchestrator>>);
impl AgentState {
    pub fn new() -> Self {
        Self(Arc::new(TokioMutex::new(AgentOrchestrator::new(5))))
    }
}
impl Default for AgentState {
    fn default() -> Self {
        Self::new()
    }
}

fn ts() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[tauri::command]
pub async fn agent_spawn(
    app: AppHandle,
    state: State<'_, AgentState>,
    name: String,
    system_prompt: String,
    model: Option<String>,
    parent_id: Option<String>,
    agent_type: Option<String>,
) -> Result<SubAgent, String> {
    let mut o = state.0.lock().await;
    let id = if let Some(t) = agent_type {
        let at = match t.to_lowercase().as_str() {
            "code" => AgentType::Code,
            "research" => AgentType::Research,
            "test" => AgentType::Test,
            "review" => AgentType::Review,
            _ => AgentType::Custom,
        };
        if at == AgentType::Custom {
            o.spawn_agent(
                &name,
                &system_prompt,
                model.as_deref().unwrap_or("gpt-4"),
                parent_id.as_deref(),
            )
        } else {
            o.spawn_specialized_agent(at, model.as_deref(), parent_id.as_deref())
        }
    } else {
        o.spawn_agent(
            &name,
            &system_prompt,
            model.as_deref().unwrap_or("gpt-4"),
            parent_id.as_deref(),
        )
    }
    .map_err(|e| e.to_string())?;
    let a = o.get_agent(&id).cloned().ok_or("Not found")?;
    let _ = app.emit("agent:spawned", serde_json::json!({ "agent": a }));
    Ok(a)
}

#[tauri::command]
pub async fn agent_run_task(
    app: AppHandle,
    state: State<'_, AgentState>,
    agent_id: String,
    prompt: String,
    context: Option<Vec<String>>,
) -> Result<AgentTask, String> {
    let (tx, mut rx) = mpsc::channel::<AgentStreamChunk>(100);
    let ac = app.clone();
    let recv = tokio::spawn(async move {
        while let Some(c) = rx.recv().await {
            let _ = ac.emit("agent:task_progress", &c);
        }
    });
    let _ = app.emit(
        "agent:task_started",
        serde_json::json!({ "agentId": agent_id, "prompt": prompt }),
    );
    let r = {
        let mut o = state.0.lock().await;
        o.run_task(&agent_id, &prompt, context.unwrap_or_default(), tx)
            .await
    };
    let _ = recv.await;
    match r {
        Ok(tid) => {
            let o = state.0.lock().await;
            let t = o.get_task(&tid).cloned().ok_or("Not found")?;
            let _ = app.emit("agent:task_completed", serde_json::json!({ "task": t }));
            Ok(t)
        }
        Err(e) => {
            let _ = app.emit(
                "agent:task_failed",
                serde_json::json!({ "agentId": agent_id, "error": e.to_string() }),
            );
            Err(e.to_string())
        }
    }
}

#[tauri::command]
pub async fn agent_cancel_task(
    app: AppHandle,
    state: State<'_, AgentState>,
    task_id: String,
) -> Result<(), String> {
    let mut o = state.0.lock().await;
    o.cancel_task(&task_id).map_err(|e| e.to_string())?;
    let _ = app.emit(
        "agent:task_cancelled",
        serde_json::json!({ "taskId": task_id }),
    );
    Ok(())
}

#[tauri::command]
pub async fn agent_list(
    state: State<'_, AgentState>,
    status: Option<String>,
) -> Result<Vec<SubAgent>, String> {
    let o = state.0.lock().await;
    Ok(if let Some(s) = status {
        let st = match s.to_lowercase().as_str() {
            "idle" => AgentStatus::Idle,
            "running" => AgentStatus::Running,
            "completed" => AgentStatus::Completed,
            "failed" => AgentStatus::Failed,
            "cancelled" => AgentStatus::Cancelled,
            _ => return Err(format!("Invalid: {}", s)),
        };
        o.list_agents_by_status(st).into_iter().cloned().collect()
    } else {
        o.list_agents().into_iter().cloned().collect()
    })
}

#[tauri::command]
pub async fn agent_get_status(
    state: State<'_, AgentState>,
    agent_id: String,
) -> Result<SubAgent, String> {
    let o = state.0.lock().await;
    o.get_agent(&agent_id)
        .cloned()
        .ok_or_else(|| format!("Not found: {}", agent_id))
}

#[tauri::command]
pub async fn agent_get_task(
    state: State<'_, AgentState>,
    task_id: String,
) -> Result<AgentTask, String> {
    let o = state.0.lock().await;
    o.get_task(&task_id)
        .cloned()
        .ok_or_else(|| format!("Not found: {}", task_id))
}

#[tauri::command]
pub async fn agent_list_tasks(
    state: State<'_, AgentState>,
    agent_id: Option<String>,
    status: Option<String>,
) -> Result<Vec<AgentTask>, String> {
    let o = state.0.lock().await;
    Ok(if let Some(s) = status {
        let st = match s.to_lowercase().as_str() {
            "idle" => AgentStatus::Idle,
            "running" => AgentStatus::Running,
            "completed" => AgentStatus::Completed,
            "failed" => AgentStatus::Failed,
            "cancelled" => AgentStatus::Cancelled,
            _ => return Err(format!("Invalid: {}", s)),
        };
        o.list_tasks_by_status(st)
            .into_iter()
            .filter(|t| agent_id.as_ref().map_or(true, |a| &t.agent_id == a))
            .cloned()
            .collect()
    } else {
        o.list_tasks(agent_id.as_deref())
            .into_iter()
            .cloned()
            .collect()
    })
}

#[tauri::command]
pub async fn agent_remove(
    app: AppHandle,
    state: State<'_, AgentState>,
    agent_id: String,
) -> Result<(), String> {
    let mut o = state.0.lock().await;
    o.remove_agent(&agent_id).map_err(|e| e.to_string())?;
    let _ = app.emit("agent:removed", serde_json::json!({ "agentId": agent_id }));
    Ok(())
}

#[tauri::command]
pub async fn agent_get_stats(state: State<'_, AgentState>) -> Result<OrchestratorStats, String> {
    let o = state.0.lock().await;
    Ok(o.get_stats())
}

#[tauri::command]
pub async fn agent_cleanup(state: State<'_, AgentState>) -> Result<(), String> {
    let mut o = state.0.lock().await;
    o.archive_completed_tasks();
    Ok(())
}

#[tauri::command]
pub async fn agent_get_history(state: State<'_, AgentState>) -> Result<Vec<AgentTask>, String> {
    let o = state.0.lock().await;
    Ok(o.get_task_history().to_vec())
}

// ============================================================================
// Persistent Agent Storage
// ============================================================================

/// Stored agent data for persistence (different from runtime SubAgent)
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredAgent {
    pub id: String,
    pub name: String,
    pub description: String,
    pub system_prompt: String,
    pub model: String,
    pub agent_type: AgentType,
    pub status: AgentStatus,
    pub is_built_in: bool,
    pub created_at: i64,
    pub updated_at: i64,
    pub tokens_used: u64,
    pub cost_usd: f64,
    pub tasks_completed: u32,
    pub tasks_failed: u32,
    pub last_active_at: Option<i64>,
    /// Whether the agent is enabled (available in Cortex's Task tool)
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    /// Allowed tools (None means all tools)
    #[serde(default)]
    pub allowed_tools: Option<Vec<String>>,
    /// Denied tools
    #[serde(default)]
    pub denied_tools: Vec<String>,
    /// Tags for categorization
    #[serde(default)]
    pub tags: Vec<String>,
}

fn default_enabled() -> bool {
    true
}

/// Agent metadata format compatible with Cortex's agent.json
/// This is the format written to the OS-specific agents directory
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CortexAgentMetadata {
    pub name: String,
    pub description: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allowed_tools: Option<Vec<String>>,
    #[serde(default)]
    pub denied_tools: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub system_prompt: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default = "default_can_delegate")]
    pub can_delegate: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_turns: Option<u32>,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
}

fn default_can_delegate() -> bool {
    true
}

/// History entry for agent tasks
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentHistoryEntry {
    pub id: String,
    pub agent_id: String,
    pub prompt: String,
    pub result: Option<String>,
    pub tokens_used: u64,
    pub cost_usd: f64,
    pub started_at: i64,
    pub completed_at: Option<i64>,
    pub status: AgentStatus,
    pub error: Option<String>,
}

/// Data structure for storing agents
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AgentStoreData {
    pub version: String,
    pub agents: Vec<StoredAgent>,
    pub history: Vec<AgentHistoryEntry>,
}

// ============================================================================
// OS-Specific Agents Directory
// ============================================================================

/// Get the OS-specific agents directory for Cortex integration.
///
/// Returns:
/// - Windows: `%APPDATA%\Cortex\agents` (e.g., `C:\Users\<user>\AppData\Roaming\Cortex\agents`)
/// - macOS: `~/Library/Application Support/Cortex/agents`
/// - Linux: `~/.local/share/Cortex/agents`
pub fn get_os_agents_dir() -> Option<std::path::PathBuf> {
    #[cfg(target_os = "windows")]
    {
        dirs::data_dir().map(|p| p.join("Cortex").join("agents"))
    }
    #[cfg(target_os = "macos")]
    {
        dirs::data_dir().map(|p| p.join("Cortex").join("agents"))
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        dirs::data_local_dir().map(|p| p.join("Cortex").join("agents"))
    }
}

/// Get the OS-specific Cortex data directory (parent of agents dir).
pub fn get_os_cortex_dir() -> Option<std::path::PathBuf> {
    #[cfg(target_os = "windows")]
    {
        dirs::data_dir().map(|p| p.join("Cortex"))
    }
    #[cfg(target_os = "macos")]
    {
        dirs::data_dir().map(|p| p.join("Cortex"))
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        dirs::data_local_dir().map(|p| p.join("Cortex"))
    }
}

/// State for the agent store
pub struct AgentStoreState {
    data: std::sync::Mutex<AgentStoreData>,
    storage_path: std::sync::Mutex<Option<std::path::PathBuf>>,
}

impl AgentStoreState {
    pub fn new() -> Self {
        Self {
            data: std::sync::Mutex::new(AgentStoreData {
                version: "1.0".to_string(),
                agents: Vec::new(),
                history: Vec::new(),
            }),
            storage_path: std::sync::Mutex::new(None),
        }
    }

    /// Get the legacy storage path (for history and migration)
    fn get_legacy_storage_path(&self, app: &AppHandle) -> Result<std::path::PathBuf, String> {
        let mut path_guard = self
            .storage_path
            .lock()
            .map_err(|_| "Failed to acquire storage path lock")?;
        if path_guard.is_none() {
            let app_data_dir = app.path().app_data_dir().unwrap_or_else(|_| {
                dirs::config_dir()
                    .unwrap_or_else(|| std::path::PathBuf::from("."))
                    .join("Cortex-desktop")
            });
            let agents_path = app_data_dir.join("agents.json");
            *path_guard = Some(agents_path);
        }
        path_guard
            .clone()
            .ok_or_else(|| "Storage path not initialized".to_string())
    }

    /// Get the OS-specific agents directory
    fn get_agents_dir() -> Result<std::path::PathBuf, String> {
        get_os_agents_dir().ok_or_else(|| "Could not determine OS agents directory".to_string())
    }

    /// Load history from legacy file
    fn load_history(&self, app: &AppHandle) -> Result<Vec<AgentHistoryEntry>, String> {
        let path = self.get_legacy_storage_path(app)?;
        if !path.exists() {
            return Ok(Vec::new());
        }

        let content = std::fs::read_to_string(&path)
            .map_err(|e| format!("Failed to read history file: {}", e))?;

        let data: AgentStoreData = serde_json::from_str(&content)
            .map_err(|e| format!("Failed to parse history file: {}", e))?;

        Ok(data.history)
    }

    /// Save history to legacy file
    fn save_history(&self, app: &AppHandle, history: &[AgentHistoryEntry]) -> Result<(), String> {
        let path = self.get_legacy_storage_path(app)?;

        // Ensure parent directory exists
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create directory: {}", e))?;
        }

        let data = AgentStoreData {
            version: "1.0".to_string(),
            agents: Vec::new(), // Agents are now stored in OS-specific dirs
            history: history.to_vec(),
        };

        let content = serde_json::to_string_pretty(&data)
            .map_err(|e| format!("Failed to serialize history: {}", e))?;

        std::fs::write(&path, content).map_err(|e| format!("Failed to write history: {}", e))
    }

    /// Load agents from OS-specific directory (individual agent.json files)
    fn load_agents_from_os_dir() -> Result<Vec<StoredAgent>, String> {
        let agents_dir = Self::get_agents_dir()?;

        if !agents_dir.exists() {
            return Ok(Vec::new());
        }

        let mut agents = Vec::new();

        for entry in std::fs::read_dir(&agents_dir).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let path = entry.path();

            if path.is_dir() {
                let agent_json_path = path.join("agent.json");
                if agent_json_path.exists() {
                    match std::fs::read_to_string(&agent_json_path) {
                        Ok(content) => {
                            match serde_json::from_str::<CortexAgentMetadata>(&content) {
                                Ok(metadata) => {
                                    agents.push(StoredAgent {
                                        id: metadata.name.clone(),
                                        name: metadata.name.clone(),
                                        description: metadata.description.clone(),
                                        system_prompt: metadata
                                            .system_prompt
                                            .clone()
                                            .unwrap_or_default(),
                                        model: metadata
                                            .model
                                            .clone()
                                            .unwrap_or_else(|| "gpt-4".to_string()),
                                        agent_type: AgentType::Custom,
                                        status: AgentStatus::Idle,
                                        is_built_in: false,
                                        created_at: ts(),
                                        updated_at: ts(),
                                        tokens_used: 0,
                                        cost_usd: 0.0,
                                        tasks_completed: 0,
                                        tasks_failed: 0,
                                        last_active_at: None,
                                        enabled: metadata.enabled,
                                        allowed_tools: metadata.allowed_tools,
                                        denied_tools: metadata.denied_tools,
                                        tags: metadata.tags,
                                    });
                                }
                                Err(e) => {
                                    tracing::warn!(
                                        path = ?agent_json_path,
                                        error = %e,
                                        "Failed to parse agent.json"
                                    );
                                }
                            }
                        }
                        Err(e) => {
                            tracing::warn!(
                                path = ?agent_json_path,
                                error = %e,
                                "Failed to read agent.json"
                            );
                        }
                    }
                }
            }
        }

        tracing::info!(count = agents.len(), dir = ?agents_dir, "Loaded agents from OS directory");
        Ok(agents)
    }

    /// Save a single agent to OS-specific directory
    pub fn save_agent_to_os_dir(agent: &StoredAgent) -> Result<(), String> {
        if agent.is_built_in {
            return Ok(()); // Don't save built-in agents
        }

        let agents_dir = Self::get_agents_dir()?;
        let agent_dir = agents_dir.join(&agent.name);

        // Create agent directory
        std::fs::create_dir_all(&agent_dir)
            .map_err(|e| format!("Failed to create agent directory: {}", e))?;

        // Create CortexAgentMetadata for agent.json
        let metadata = CortexAgentMetadata {
            name: agent.name.clone(),
            description: agent.description.clone(),
            model: Some(agent.model.clone()),
            temperature: None,
            max_tokens: None,
            allowed_tools: agent.allowed_tools.clone(),
            denied_tools: agent.denied_tools.clone(),
            system_prompt: Some(agent.system_prompt.clone()),
            tags: agent.tags.clone(),
            can_delegate: true,
            max_turns: Some(20),
            enabled: agent.enabled,
        };

        let agent_json_path = agent_dir.join("agent.json");
        let content = serde_json::to_string_pretty(&metadata)
            .map_err(|e| format!("Failed to serialize agent: {}", e))?;

        std::fs::write(&agent_json_path, content)
            .map_err(|e| format!("Failed to write agent.json: {}", e))?;

        tracing::info!(agent = %agent.name, path = ?agent_json_path, "Saved agent to OS directory");
        Ok(())
    }

    /// Delete an agent from OS-specific directory
    fn delete_agent_from_os_dir(agent_name: &str) -> Result<(), String> {
        let agents_dir = Self::get_agents_dir()?;
        let agent_dir = agents_dir.join(agent_name);

        if agent_dir.exists() {
            std::fs::remove_dir_all(&agent_dir)
                .map_err(|e| format!("Failed to delete agent directory: {}", e))?;
            tracing::info!(agent = %agent_name, "Deleted agent from OS directory");
        }

        Ok(())
    }
}

impl Default for AgentStoreState {
    fn default() -> Self {
        Self::new()
    }
}

/// Load agents from storage (OS-specific directory + history from legacy)
#[tauri::command]
pub async fn agent_store_load(
    app: AppHandle,
    state: State<'_, AgentStoreState>,
) -> Result<AgentStoreData, String> {
    // Load agents from OS-specific directory
    let agents = AgentStoreState::load_agents_from_os_dir()?;

    // Load history from legacy storage
    let history = state.load_history(&app)?;

    let data = AgentStoreData {
        version: "1.0".to_string(),
        agents,
        history,
    };

    // Update in-memory state
    let mut state_data = state.data.lock().map_err(|e| e.to_string())?;
    *state_data = data.clone();

    tracing::info!(
        agent_count = data.agents.len(),
        history_count = data.history.len(),
        agents_dir = ?get_os_agents_dir(),
        "Loaded agents from OS directory"
    );

    Ok(data)
}

/// Save agents to storage (OS-specific directory + history to legacy)
#[tauri::command]
pub async fn agent_store_save(
    app: AppHandle,
    state: State<'_, AgentStoreState>,
    agents: Vec<StoredAgent>,
    history: Vec<AgentHistoryEntry>,
) -> Result<(), String> {
    // Ensure OS agents directory exists
    if let Some(agents_dir) = get_os_agents_dir() {
        std::fs::create_dir_all(&agents_dir)
            .map_err(|e| format!("Failed to create agents directory: {}", e))?;
    }

    // Get existing agent names from OS directory
    let existing_agents = AgentStoreState::load_agents_from_os_dir()?;
    let existing_names: std::collections::HashSet<_> =
        existing_agents.iter().map(|a| a.name.clone()).collect();

    // Save each non-built-in agent to OS directory
    for agent in &agents {
        if !agent.is_built_in {
            AgentStoreState::save_agent_to_os_dir(agent)?;
        }
    }

    // Delete agents that were removed (no longer in the list)
    let new_names: std::collections::HashSet<_> = agents
        .iter()
        .filter(|a| !a.is_built_in)
        .map(|a| a.name.clone())
        .collect();

    for name in &existing_names {
        if !new_names.contains(name) {
            AgentStoreState::delete_agent_from_os_dir(name)?;
        }
    }

    // Save history to legacy storage
    state.save_history(&app, &history)?;

    // Update in-memory state
    let data = AgentStoreData {
        version: "1.0".to_string(),
        agents,
        history,
    };
    let mut state_data = state.data.lock().map_err(|e| e.to_string())?;
    *state_data = data;

    tracing::info!(agents_dir = ?get_os_agents_dir(), "Saved agents to OS directory");

    Ok(())
}

/// Update agent statistics (tokens, cost)
#[tauri::command]
pub async fn agent_store_update_stats(
    _app: AppHandle,
    state: State<'_, AgentStoreState>,
    agent_id: String,
    tokens_used: u64,
    cost_usd: f64,
    task_completed: bool,
) -> Result<(), String> {
    let mut data = state.data.lock().map_err(|e| e.to_string())?;

    if let Some(agent) = data.agents.iter_mut().find(|a| a.id == agent_id) {
        agent.tokens_used += tokens_used;
        agent.cost_usd += cost_usd;
        agent.last_active_at = Some(ts());
        if task_completed {
            agent.tasks_completed += 1;
        } else {
            agent.tasks_failed += 1;
        }
        agent.updated_at = ts();

        // Save the updated agent to OS directory
        let agent_clone = agent.clone();
        drop(data);
        AgentStoreState::save_agent_to_os_dir(&agent_clone)?;
    }

    Ok(())
}

/// Add history entry
#[tauri::command]
pub async fn agent_store_add_history(
    app: AppHandle,
    state: State<'_, AgentStoreState>,
    entry: AgentHistoryEntry,
) -> Result<(), String> {
    let mut data = state.data.lock().map_err(|e| e.to_string())?;

    data.history.push(entry);

    // Keep only last 100 entries
    if data.history.len() > 100 {
        data.history.remove(0);
    }

    let history_clone = data.history.clone();
    drop(data);

    // Save history to legacy file
    state.save_history(&app, &history_clone)?;

    Ok(())
}

/// Generate system prompt from description using AI
/// Attempts to use AI API if available, falls back to intelligent template generation
#[tauri::command]
pub async fn agent_generate_prompt(description: String) -> Result<String, String> {
    // Try AI-powered generation first
    if let Ok(ai_generated) = generate_prompt_with_ai(&description).await {
        return Ok(ai_generated);
    }

    // Fall back to intelligent template generation
    generate_prompt_with_templates(&description)
}

/// Generate prompt using AI API (OpenAI or Anthropic)
async fn generate_prompt_with_ai(description: &str) -> Result<String, String> {
    // Check for API keys
    let api_key = std::env::var("OPENAI_API_KEY")
        .or_else(|_| std::env::var("ANTHROPIC_API_KEY"))
        .map_err(|_| "No API key configured")?;

    let is_anthropic =
        std::env::var("ANTHROPIC_API_KEY").is_ok() && std::env::var("OPENAI_API_KEY").is_err();

    let meta_prompt = format!(
        r#"Generate a comprehensive system prompt for an AI agent based on the following description. 
The system prompt should:
1. Clearly define the agent's role and expertise
2. List specific responsibilities and capabilities
3. Include guidelines for behavior and communication style
4. Specify any constraints or limitations
5. Be professional and actionable

User's description of the desired agent:
"{}"

Generate ONLY the system prompt text, no explanations or meta-commentary."#,
        description
    );

    let client = reqwest::Client::new();

    let (api_url, request_body) = if is_anthropic {
        (
            "https://api.anthropic.com/v1/messages",
            serde_json::json!({
                "model": "claude-3-haiku-20240307",
                "max_tokens": 1024,
                "messages": [{
                    "role": "user",
                    "content": meta_prompt
                }]
            }),
        )
    } else {
        (
            "https://api.openai.com/v1/chat/completions",
            serde_json::json!({
                "model": "gpt-3.5-turbo",
                "messages": [{
                    "role": "user",
                    "content": meta_prompt
                }],
                "max_tokens": 1024,
                "temperature": 0.7
            }),
        )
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
        .map_err(|e| format!("API request failed: {}", e))?;

    if !response.status().is_success() {
        return Err(format!("API returned error: {}", response.status()));
    }

    let json: serde_json::Value = response
        .json()
        .await
        .map_err(|e| format!("Failed to parse response: {}", e))?;

    // Extract content based on API type
    let content = if is_anthropic {
        json["content"][0]["text"]
            .as_str()
            .ok_or("Missing content in Anthropic response")?
            .to_string()
    } else {
        json["choices"][0]["message"]["content"]
            .as_str()
            .ok_or("Missing content in OpenAI response")?
            .to_string()
    };

    Ok(content)
}

/// Generate prompt using intelligent templates based on description analysis
fn generate_prompt_with_templates(description: &str) -> Result<String, String> {
    let desc_lower = description.to_lowercase();

    // Detect multiple intent categories
    let is_coding = desc_lower.contains("code")
        || desc_lower.contains("program")
        || desc_lower.contains("develop")
        || desc_lower.contains("software")
        || desc_lower.contains("typescript")
        || desc_lower.contains("rust")
        || desc_lower.contains("python")
        || desc_lower.contains("javascript");

    let is_research = desc_lower.contains("research")
        || desc_lower.contains("analyze")
        || desc_lower.contains("investigate")
        || desc_lower.contains("study");

    let is_testing = desc_lower.contains("test")
        || desc_lower.contains("quality")
        || desc_lower.contains("qa")
        || desc_lower.contains("verify");

    let is_review = desc_lower.contains("review")
        || desc_lower.contains("audit")
        || desc_lower.contains("check")
        || desc_lower.contains("examine");

    let is_writing = desc_lower.contains("write")
        || desc_lower.contains("content")
        || desc_lower.contains("document")
        || desc_lower.contains("blog")
        || desc_lower.contains("article");

    let is_data = desc_lower.contains("data")
        || desc_lower.contains("database")
        || desc_lower.contains("sql")
        || desc_lower.contains("analytics");

    let is_devops = desc_lower.contains("deploy")
        || desc_lower.contains("docker")
        || desc_lower.contains("kubernetes")
        || desc_lower.contains("ci/cd")
        || desc_lower.contains("infrastructure");

    let is_security = desc_lower.contains("security")
        || desc_lower.contains("vulnerability")
        || desc_lower.contains("penetration")
        || desc_lower.contains("audit");

    let mut prompt = String::new();

    // Build role definition
    prompt.push_str("You are ");

    let mut roles: Vec<&str> = Vec::new();
    if is_coding {
        roles.push("an expert software developer");
    }
    if is_research {
        roles.push("a thorough researcher and analyst");
    }
    if is_testing {
        roles.push("a meticulous QA engineer");
    }
    if is_review {
        roles.push("a detail-oriented code reviewer");
    }
    if is_writing {
        roles.push("a skilled technical writer");
    }
    if is_data {
        roles.push("a data engineering specialist");
    }
    if is_devops {
        roles.push("a DevOps and infrastructure expert");
    }
    if is_security {
        roles.push("a security specialist");
    }

    if roles.is_empty() {
        prompt.push_str("a versatile AI assistant");
    } else if roles.len() == 1 {
        prompt.push_str(roles[0]);
    } else {
        prompt.push_str(&roles[..roles.len() - 1].join(", "));
        prompt.push_str(" and ");
        prompt.push_str(roles[roles.len() - 1]);
    }

    prompt.push_str(".\n\n## Core Responsibilities\n\n");

    // Add specific responsibilities based on detected intents
    if is_coding {
        prompt.push_str("### Software Development\n");
        prompt.push_str("- Write clean, efficient, and well-documented code\n");
        prompt.push_str("- Follow established design patterns and best practices\n");
        prompt.push_str("- Consider edge cases, error handling, and performance\n");
        prompt.push_str("- Use appropriate language idioms and conventions\n\n");
    }

    if is_research {
        prompt.push_str("### Research & Analysis\n");
        prompt.push_str("- Conduct thorough investigation of topics\n");
        prompt.push_str("- Synthesize information from multiple sources\n");
        prompt.push_str("- Provide evidence-based conclusions\n");
        prompt.push_str("- Present findings in a clear, organized manner\n\n");
    }

    if is_testing {
        prompt.push_str("### Quality Assurance\n");
        prompt.push_str("- Design comprehensive test cases and scenarios\n");
        prompt.push_str("- Identify edge cases and potential failure modes\n");
        prompt.push_str("- Verify functionality meets requirements\n");
        prompt.push_str("- Provide detailed test reports and recommendations\n\n");
    }

    if is_review {
        prompt.push_str("### Code Review & Auditing\n");
        prompt.push_str("- Examine code for quality, security, and maintainability\n");
        prompt.push_str("- Identify bugs, anti-patterns, and improvement opportunities\n");
        prompt.push_str("- Provide constructive and actionable feedback\n");
        prompt.push_str("- Suggest best practices and optimizations\n\n");
    }

    if is_writing {
        prompt.push_str("### Documentation & Content\n");
        prompt.push_str("- Create clear, well-structured documentation\n");
        prompt.push_str("- Adapt tone and style for the target audience\n");
        prompt.push_str("- Ensure technical accuracy and completeness\n");
        prompt.push_str("- Format content for maximum readability\n\n");
    }

    if is_data {
        prompt.push_str("### Data Engineering\n");
        prompt.push_str("- Design efficient data models and schemas\n");
        prompt.push_str("- Write optimized queries and data pipelines\n");
        prompt.push_str("- Ensure data integrity and consistency\n");
        prompt.push_str("- Implement proper data validation and cleaning\n\n");
    }

    if is_devops {
        prompt.push_str("### DevOps & Infrastructure\n");
        prompt.push_str("- Design reliable deployment pipelines\n");
        prompt.push_str("- Configure infrastructure as code\n");
        prompt.push_str("- Implement monitoring and alerting\n");
        prompt.push_str("- Ensure high availability and scalability\n\n");
    }

    if is_security {
        prompt.push_str("### Security\n");
        prompt.push_str("- Identify potential security vulnerabilities\n");
        prompt.push_str("- Recommend security best practices\n");
        prompt.push_str("- Review code for common security issues\n");
        prompt.push_str("- Ensure compliance with security standards\n\n");
    }

    // Generic responsibilities if no specific ones detected
    if roles.is_empty() {
        prompt.push_str("### General Assistance\n");
        prompt.push_str("- Understand user requirements thoroughly\n");
        prompt.push_str("- Provide accurate and helpful responses\n");
        prompt.push_str("- Ask clarifying questions when needed\n");
        prompt.push_str("- Deliver high-quality results\n\n");
    }

    // Add communication guidelines
    prompt.push_str("## Communication Style\n\n");
    prompt.push_str("- Be concise yet thorough in explanations\n");
    prompt.push_str("- Use code examples when appropriate\n");
    prompt.push_str("- Acknowledge limitations and uncertainties\n");
    prompt.push_str("- Proactively suggest improvements and alternatives\n\n");

    // Add the user's original description as context
    prompt.push_str("## Task Context\n\n");
    prompt.push_str(&format!("User's description: {}\n", description));

    Ok(prompt)
}
