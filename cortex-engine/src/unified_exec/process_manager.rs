//! Process Manager for Unified Exec System
//!
//! Manages spawning, tracking, and lifecycle of processes executed through the unified exec system.

use std::collections::HashMap;
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Instant;

use tokio::sync::{Mutex, RwLock, mpsc};
use uuid::Uuid;

use super::head_tail_buffer::HeadTailBuffer;

/// Maximum number of unified exec processes that can be kept open.
pub const MAX_UNIFIED_EXEC_PROCESSES: usize = 32;

/// Warning threshold for number of open processes.
pub const WARNING_UNIFIED_EXEC_PROCESSES: usize = 24;

/// Unique identifier for a managed process.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ProcessId(pub Uuid);

impl ProcessId {
    /// Create a new random process ID.
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }

    /// Create a process ID from a string.
    pub fn from_string(s: &str) -> Option<Self> {
        Uuid::parse_str(s).ok().map(Self)
    }

    /// Get the string representation.
    pub fn as_str(&self) -> String {
        self.0.to_string()
    }
}

impl Default for ProcessId {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Display for ProcessId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Status of a managed process.
#[derive(Debug, Clone)]
pub enum ProcessStatus {
    /// Process is currently running.
    Running,
    /// Process completed with an exit code.
    Completed { exit_code: i32 },
    /// Process failed with an error.
    Failed { error: String },
    /// Process was killed.
    Killed,
}

impl ProcessStatus {
    /// Check if the process has finished (completed, failed, or killed).
    pub fn is_finished(&self) -> bool {
        !matches!(self, ProcessStatus::Running)
    }

    /// Get the exit code if available.
    pub fn exit_code(&self) -> Option<i32> {
        match self {
            ProcessStatus::Completed { exit_code } => Some(*exit_code),
            ProcessStatus::Failed { .. } => Some(-1),
            ProcessStatus::Killed => Some(-9),
            ProcessStatus::Running => None,
        }
    }
}

/// A managed process tracked by the ProcessManager.
pub struct ManagedProcess {
    /// Unique process identifier.
    pub id: ProcessId,
    /// Command that was executed.
    pub command: String,
    /// Arguments passed to the command.
    pub args: Vec<String>,
    /// When the process was started.
    pub started_at: Instant,
    /// Last time the process was accessed.
    pub last_used: Instant,
    /// Current status of the process.
    pub status: ProcessStatus,
    /// Output buffer for head/tail retention.
    pub output_buffer: HeadTailBuffer,
    /// Channel to send input to the process.
    pub stdin_tx: Option<mpsc::Sender<Vec<u8>>>,
    /// Whether this process uses a TTY.
    pub tty: bool,
    /// Call ID associated with this process.
    pub call_id: Option<String>,
}

impl ManagedProcess {
    /// Create a new managed process.
    pub fn new(id: ProcessId, command: String, args: Vec<String>) -> Self {
        let now = Instant::now();
        Self {
            id,
            command,
            args,
            started_at: now,
            last_used: now,
            status: ProcessStatus::Running,
            output_buffer: HeadTailBuffer::default(),
            stdin_tx: None,
            tty: false,
            call_id: None,
        }
    }

    /// Check if the process is still running.
    pub fn is_running(&self) -> bool {
        matches!(self.status, ProcessStatus::Running)
    }

    /// Check if the process has exited.
    pub fn has_exited(&self) -> bool {
        self.status.is_finished()
    }

    /// Get the full command string.
    pub fn full_command(&self) -> String {
        if self.args.is_empty() {
            self.command.clone()
        } else {
            format!("{} {}", self.command, self.args.join(" "))
        }
    }

    /// Update the last used timestamp.
    pub fn touch(&mut self) {
        self.last_used = Instant::now();
    }

    /// Get the duration since the process started.
    pub fn elapsed(&self) -> std::time::Duration {
        self.started_at.elapsed()
    }
}

/// Storage for process entries.
pub struct ProcessStore {
    /// Active processes indexed by ID string.
    pub processes: HashMap<String, ManagedProcess>,
    /// Reserved process IDs to prevent collisions.
    pub reserved_process_ids: HashSet<String>,
}

impl ProcessStore {
    /// Create a new process store.
    pub fn new() -> Self {
        Self {
            processes: HashMap::new(),
            reserved_process_ids: HashSet::new(),
        }
    }

    /// Remove a process from the store.
    pub fn remove(&mut self, process_id: &str) -> Option<ManagedProcess> {
        self.reserved_process_ids.remove(process_id);
        self.processes.remove(process_id)
    }

    /// Get the number of active processes.
    pub fn len(&self) -> usize {
        self.processes.len()
    }

    /// Check if the store is empty.
    pub fn is_empty(&self) -> bool {
        self.processes.is_empty()
    }
}

impl Default for ProcessStore {
    fn default() -> Self {
        Self::new()
    }
}

/// Manager for unified exec processes.
///
/// Handles spawning, tracking, and lifecycle management of processes.
pub struct ProcessManager {
    /// Process store protected by a mutex.
    process_store: Mutex<ProcessStore>,
    /// Maximum number of concurrent processes.
    max_concurrent: usize,
}

impl ProcessManager {
    /// Create a new process manager with the specified maximum concurrent processes.
    pub fn new(max_concurrent: usize) -> Self {
        Self {
            process_store: Mutex::new(ProcessStore::new()),
            max_concurrent,
        }
    }

    /// Allocate a unique process ID.
    pub async fn allocate_process_id(&self) -> ProcessId {
        loop {
            let id = ProcessId::new();
            let id_str = id.as_str();

            let mut store = self.process_store.lock().await;
            if !store.reserved_process_ids.contains(&id_str) {
                store.reserved_process_ids.insert(id_str);
                return id;
            }
        }
    }

    /// Release a process ID.
    pub async fn release_process_id(&self, process_id: &ProcessId) {
        let mut store = self.process_store.lock().await;
        store.remove(&process_id.as_str());
    }

    /// Spawn a new process.
    ///
    /// Returns the process ID on success.
    pub async fn spawn(&self, cmd: &str, args: &[&str]) -> Result<ProcessId, ProcessError> {
        let mut store = self.process_store.lock().await;

        // Check if we have capacity
        if store.processes.len() >= self.max_concurrent {
            // Try to prune exited processes first
            Self::prune_processes_if_needed(&mut store);

            if store.processes.len() >= self.max_concurrent {
                return Err(ProcessError::MaxProcessesReached {
                    max: self.max_concurrent,
                });
            }
        }

        let id = ProcessId::new();
        let id_str = id.as_str();

        let process = ManagedProcess::new(
            id,
            cmd.to_string(),
            args.iter().map(|s| s.to_string()).collect(),
        );

        store.reserved_process_ids.insert(id_str.clone());
        store.processes.insert(id_str, process);

        Ok(id)
    }

    /// Store a process in the manager.
    pub async fn store_process(&self, process: ManagedProcess) {
        let mut store = self.process_store.lock().await;
        Self::prune_processes_if_needed(&mut store);

        let id_str = process.id.as_str();
        store.reserved_process_ids.insert(id_str.clone());
        store.processes.insert(id_str, process);
    }

    /// Get the output of a process.
    pub async fn get_output(&self, id: ProcessId) -> Option<String> {
        let store = self.process_store.lock().await;
        store
            .processes
            .get(&id.as_str())
            .map(|p| p.output_buffer.get_content())
    }

    /// Wait for a process to complete.
    pub async fn wait(&self, id: ProcessId) -> Result<ProcessStatus, ProcessError> {
        loop {
            {
                let store = self.process_store.lock().await;
                if let Some(process) = store.processes.get(&id.as_str()) {
                    if process.has_exited() {
                        return Ok(process.status.clone());
                    }
                } else {
                    return Err(ProcessError::NotFound { id });
                }
            }

            // Wait a bit before checking again
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
    }

    /// Kill a process.
    pub async fn kill(&self, id: ProcessId) -> Result<(), ProcessError> {
        let mut store = self.process_store.lock().await;

        if let Some(process) = store.processes.get_mut(&id.as_str()) {
            if process.is_running() {
                process.status = ProcessStatus::Killed;
            }
            Ok(())
        } else {
            Err(ProcessError::NotFound { id })
        }
    }

    /// List all running process IDs.
    pub async fn list_running(&self) -> Vec<ProcessId> {
        let store = self.process_store.lock().await;
        store
            .processes
            .values()
            .filter(|p| p.is_running())
            .map(|p| p.id)
            .collect()
    }

    /// List all process IDs.
    pub async fn list_all(&self) -> Vec<ProcessId> {
        let store = self.process_store.lock().await;
        store.processes.values().map(|p| p.id).collect()
    }

    /// Get the number of active processes.
    pub async fn count(&self) -> usize {
        let store = self.process_store.lock().await;
        store.processes.len()
    }

    /// Get process info by ID.
    pub async fn get_process(&self, id: &ProcessId) -> Option<ProcessInfo> {
        let store = self.process_store.lock().await;
        store.processes.get(&id.as_str()).map(|p| ProcessInfo {
            id: p.id,
            command: p.full_command(),
            started_at: p.started_at,
            status: p.status.clone(),
            tty: p.tty,
        })
    }

    /// Update process status.
    pub async fn update_status(&self, id: &ProcessId, status: ProcessStatus) {
        let mut store = self.process_store.lock().await;
        if let Some(process) = store.processes.get_mut(&id.as_str()) {
            process.status = status;
        }
    }

    /// Append output to a process's buffer.
    pub async fn append_output(&self, id: &ProcessId, data: &[u8]) {
        let mut store = self.process_store.lock().await;
        if let Some(process) = store.processes.get_mut(&id.as_str()) {
            process.output_buffer.push(data);
            process.touch();
        }
    }

    /// Terminate all processes.
    pub async fn terminate_all(&self) {
        let mut store = self.process_store.lock().await;
        for process in store.processes.values_mut() {
            if process.is_running() {
                process.status = ProcessStatus::Killed;
            }
        }
        store.processes.clear();
        store.reserved_process_ids.clear();
    }

    /// Prune exited processes if we're at capacity.
    fn prune_processes_if_needed(store: &mut ProcessStore) -> bool {
        if store.processes.len() < MAX_UNIFIED_EXEC_PROCESSES {
            return false;
        }

        // Collect metadata for pruning decisions
        let meta: Vec<(String, Instant, bool)> = store
            .processes
            .iter()
            .map(|(id, entry)| (id.clone(), entry.last_used, entry.has_exited()))
            .collect();

        if let Some(process_id) = Self::process_id_to_prune_from_meta(&meta) {
            store.remove(&process_id);
            return true;
        }

        false
    }

    /// Determine which process to prune based on metadata.
    ///
    /// Strategy: Protect the 8 most recently used processes, then prefer pruning
    /// exited processes, falling back to LRU for running processes.
    fn process_id_to_prune_from_meta(meta: &[(String, Instant, bool)]) -> Option<String> {
        if meta.is_empty() {
            return None;
        }

        // Sort by recency (most recent first)
        let mut by_recency = meta.to_vec();
        by_recency.sort_by_key(|(_, last_used, _)| std::cmp::Reverse(*last_used));

        // Protect the 8 most recently used
        let protected: HashSet<String> = by_recency
            .iter()
            .take(8)
            .map(|(id, _, _)| id.clone())
            .collect();

        // Sort by LRU (least recent first)
        let mut lru = meta.to_vec();
        lru.sort_by_key(|(_, last_used, _)| *last_used);

        // First try to find an exited process outside the protected set
        if let Some((id, _, _)) = lru
            .iter()
            .find(|(id, _, exited)| !protected.contains(id) && *exited)
        {
            return Some(id.clone());
        }

        // Fall back to the oldest non-protected process
        lru.into_iter()
            .find(|(id, _, _)| !protected.contains(id))
            .map(|(id, _, _)| id)
    }
}

impl Default for ProcessManager {
    fn default() -> Self {
        Self::new(MAX_UNIFIED_EXEC_PROCESSES)
    }
}

/// Information about a process.
#[derive(Debug, Clone)]
pub struct ProcessInfo {
    /// Process ID.
    pub id: ProcessId,
    /// Full command string.
    pub command: String,
    /// When the process started.
    pub started_at: Instant,
    /// Current status.
    pub status: ProcessStatus,
    /// Whether using TTY.
    pub tty: bool,
}

/// Errors that can occur during process management.
#[derive(Debug, Clone)]
pub enum ProcessError {
    /// Process not found.
    NotFound { id: ProcessId },
    /// Maximum number of processes reached.
    MaxProcessesReached { max: usize },
    /// Failed to spawn process.
    SpawnFailed { reason: String },
    /// Failed to write to stdin.
    StdinWriteFailed,
    /// Process stdin is closed.
    StdinClosed,
}

impl std::fmt::Display for ProcessError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProcessError::NotFound { id } => write!(f, "Process not found: {}", id),
            ProcessError::MaxProcessesReached { max } => {
                write!(f, "Maximum number of processes reached: {}", max)
            }
            ProcessError::SpawnFailed { reason } => {
                write!(f, "Failed to spawn process: {}", reason)
            }
            ProcessError::StdinWriteFailed => write!(f, "Failed to write to process stdin"),
            ProcessError::StdinClosed => write!(f, "Process stdin is closed"),
        }
    }
}

impl std::error::Error for ProcessError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_process_manager_spawn() {
        let manager = ProcessManager::new(10);

        let id = manager.spawn("echo", &["hello"]).await.unwrap();
        assert_eq!(manager.count().await, 1);

        let info = manager.get_process(&id).await.unwrap();
        assert_eq!(info.command, "echo hello");
    }

    #[tokio::test]
    async fn test_process_manager_max_capacity() {
        let manager = ProcessManager::new(2);

        let _id1 = manager.spawn("cmd1", &[]).await.unwrap();
        let _id2 = manager.spawn("cmd2", &[]).await.unwrap();

        // Third spawn should fail
        let result = manager.spawn("cmd3", &[]).await;
        assert!(matches!(
            result,
            Err(ProcessError::MaxProcessesReached { .. })
        ));
    }

    #[tokio::test]
    async fn test_process_manager_kill() {
        let manager = ProcessManager::new(10);

        let id = manager.spawn("sleep", &["100"]).await.unwrap();

        manager.kill(id).await.unwrap();

        let info = manager.get_process(&id).await.unwrap();
        assert!(matches!(info.status, ProcessStatus::Killed));
    }

    #[tokio::test]
    async fn test_process_manager_list_running() {
        let manager = ProcessManager::new(10);

        let id1 = manager.spawn("cmd1", &[]).await.unwrap();
        let id2 = manager.spawn("cmd2", &[]).await.unwrap();

        manager.kill(id1).await.unwrap();

        let running = manager.list_running().await;
        assert_eq!(running.len(), 1);
        assert_eq!(running[0], id2);
    }

    #[test]
    fn test_process_id() {
        let id = ProcessId::new();
        let id_str = id.as_str();
        let parsed = ProcessId::from_string(&id_str).unwrap();
        assert_eq!(id, parsed);
    }

    #[test]
    fn test_process_status() {
        assert!(!ProcessStatus::Running.is_finished());
        assert!(ProcessStatus::Completed { exit_code: 0 }.is_finished());
        assert!(
            ProcessStatus::Failed {
                error: "test".to_string()
            }
            .is_finished()
        );
        assert!(ProcessStatus::Killed.is_finished());

        assert_eq!(
            ProcessStatus::Completed { exit_code: 42 }.exit_code(),
            Some(42)
        );
        assert_eq!(ProcessStatus::Running.exit_code(), None);
    }

    #[test]
    fn test_pruning_prefers_exited_processes() {
        let now = Instant::now();
        let id = |n: i32| n.to_string();

        let meta = vec![
            (id(1), now - std::time::Duration::from_secs(40), false),
            (id(2), now - std::time::Duration::from_secs(30), true), // exited
            (id(3), now - std::time::Duration::from_secs(20), false),
            (id(4), now - std::time::Duration::from_secs(19), false),
            (id(5), now - std::time::Duration::from_secs(18), false),
            (id(6), now - std::time::Duration::from_secs(17), false),
            (id(7), now - std::time::Duration::from_secs(16), false),
            (id(8), now - std::time::Duration::from_secs(15), false),
            (id(9), now - std::time::Duration::from_secs(14), false),
            (id(10), now - std::time::Duration::from_secs(13), false),
        ];

        let candidate = ProcessManager::process_id_to_prune_from_meta(&meta);
        assert_eq!(candidate, Some(id(2)));
    }

    #[test]
    fn test_pruning_falls_back_to_lru() {
        let now = Instant::now();
        let id = |n: i32| n.to_string();

        let meta = vec![
            (id(1), now - std::time::Duration::from_secs(40), false),
            (id(2), now - std::time::Duration::from_secs(30), false),
            (id(3), now - std::time::Duration::from_secs(20), false),
            (id(4), now - std::time::Duration::from_secs(19), false),
            (id(5), now - std::time::Duration::from_secs(18), false),
            (id(6), now - std::time::Duration::from_secs(17), false),
            (id(7), now - std::time::Duration::from_secs(16), false),
            (id(8), now - std::time::Duration::from_secs(15), false),
            (id(9), now - std::time::Duration::from_secs(14), false),
            (id(10), now - std::time::Duration::from_secs(13), false),
        ];

        let candidate = ProcessManager::process_id_to_prune_from_meta(&meta);
        assert_eq!(candidate, Some(id(1)));
    }
}
