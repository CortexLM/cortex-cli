//! Session storage - metadata and message history persistence.
//!
//! Provides unified storage for:
//! - Session metadata (JSON files)
//! - Message history (JSONL files for append-only efficiency)

use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::Path;

use chrono::Utc;
use serde::{Deserialize, Serialize};
use tokio::fs;
use tracing::{debug, info, warn};
use uuid::Uuid;

use crate::error::{Result, StorageError};
use crate::paths::CortexPaths;

/// Session metadata stored on disk.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredSession {
    /// Unique session identifier.
    pub id: String,
    /// Model used for this session.
    pub model: String,
    /// Working directory.
    pub cwd: String,
    /// Creation timestamp (Unix seconds).
    pub created_at: i64,
    /// Last update timestamp (Unix seconds).
    pub updated_at: i64,
    /// Session title (auto-generated from first message or user-set).
    #[serde(default)]
    pub title: Option<String>,
}

impl StoredSession {
    /// Create a new session with generated ID.
    pub fn new(model: impl Into<String>, cwd: impl Into<String>) -> Self {
        let now = Utc::now().timestamp();
        Self {
            id: Uuid::new_v4().to_string(),
            model: model.into(),
            cwd: cwd.into(),
            created_at: now,
            updated_at: now,
            title: None,
        }
    }

    /// Create a new session with a specific ID.
    pub fn with_id(
        id: impl Into<String>,
        model: impl Into<String>,
        cwd: impl Into<String>,
    ) -> Self {
        let now = Utc::now().timestamp();
        Self {
            id: id.into(),
            model: model.into(),
            cwd: cwd.into(),
            created_at: now,
            updated_at: now,
            title: None,
        }
    }

    /// Update the timestamp to now.
    pub fn touch(&mut self) {
        self.updated_at = Utc::now().timestamp();
    }
}

/// A message stored in session history.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredMessage {
    /// Unique message identifier.
    pub id: String,
    /// Role: "user" or "assistant".
    pub role: String,
    /// Message content.
    pub content: String,
    /// Timestamp (Unix seconds).
    pub timestamp: i64,
    /// Tool calls made during this message.
    #[serde(default)]
    pub tool_calls: Vec<StoredToolCall>,
}

impl StoredMessage {
    /// Create a new user message.
    pub fn user(content: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            role: "user".to_string(),
            content: content.into(),
            timestamp: Utc::now().timestamp(),
            tool_calls: Vec::new(),
        }
    }

    /// Create a new assistant message.
    pub fn assistant(content: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            role: "assistant".to_string(),
            content: content.into(),
            timestamp: Utc::now().timestamp(),
            tool_calls: Vec::new(),
        }
    }

    /// Add a tool call to this message.
    pub fn with_tool_call(mut self, tool_call: StoredToolCall) -> Self {
        self.tool_calls.push(tool_call);
        self
    }
}

/// A tool call record.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredToolCall {
    /// Tool call identifier.
    pub id: String,
    /// Tool name.
    pub name: String,
    /// Tool input (JSON).
    pub input: serde_json::Value,
    /// Tool output (if completed).
    #[serde(default)]
    pub output: Option<String>,
    /// Whether the tool call succeeded.
    #[serde(default)]
    pub success: bool,
    /// Duration in milliseconds.
    #[serde(default)]
    pub duration_ms: Option<u64>,
}

/// Session summary for listing (lighter than full session).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionSummary {
    pub id: String,
    pub title: Option<String>,
    pub model: String,
    pub cwd: String,
    pub created_at: i64,
    pub updated_at: i64,
}

impl From<StoredSession> for SessionSummary {
    fn from(session: StoredSession) -> Self {
        Self {
            id: session.id,
            title: session.title,
            model: session.model,
            cwd: session.cwd,
            created_at: session.created_at,
            updated_at: session.updated_at,
        }
    }
}

/// Centralized session storage manager.
#[derive(Debug, Clone)]
pub struct SessionStorage {
    paths: CortexPaths,
}

impl SessionStorage {
    /// Create a new session storage with automatic path detection.
    pub fn new() -> Result<Self> {
        let paths = CortexPaths::new()?;
        Ok(Self { paths })
    }

    /// Create session storage with custom paths.
    pub fn with_paths(paths: CortexPaths) -> Self {
        Self { paths }
    }

    /// Initialize storage (create directories).
    pub async fn init(&self) -> Result<()> {
        self.paths.ensure_dirs_async().await?;
        info!(data_dir = %self.paths.data_dir.display(), "Session storage initialized");
        Ok(())
    }

    /// Initialize storage synchronously.
    pub fn init_sync(&self) -> Result<()> {
        self.paths.ensure_dirs()?;
        info!(data_dir = %self.paths.data_dir.display(), "Session storage initialized");
        Ok(())
    }

    /// Get the underlying paths.
    pub fn paths(&self) -> &CortexPaths {
        &self.paths
    }

    // ========================================================================
    // Session CRUD operations
    // ========================================================================

    /// List all sessions, sorted by most recent first.
    pub async fn list_sessions(&self) -> Result<Vec<SessionSummary>> {
        let mut sessions = Vec::new();

        if !self.paths.sessions_dir.exists() {
            return Ok(sessions);
        }

        let mut entries = fs::read_dir(&self.paths.sessions_dir).await?;
        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();
            if path.extension().map(|e| e == "json").unwrap_or(false) {
                match self.load_session_from_path(&path).await {
                    Ok(session) => sessions.push(session.into()),
                    Err(e) => warn!(path = %path.display(), error = %e, "Failed to load session"),
                }
            }
        }

        // Sort by updated_at descending (newest first)
        sessions.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        Ok(sessions)
    }

    /// List all sessions synchronously.
    pub fn list_sessions_sync(&self) -> Result<Vec<SessionSummary>> {
        let mut sessions = Vec::new();

        if !self.paths.sessions_dir.exists() {
            return Ok(sessions);
        }

        for entry in std::fs::read_dir(&self.paths.sessions_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().map(|e| e == "json").unwrap_or(false) {
                match self.load_session_from_path_sync(&path) {
                    Ok(session) => sessions.push(session.into()),
                    Err(e) => warn!(path = %path.display(), error = %e, "Failed to load session"),
                }
            }
        }

        sessions.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        Ok(sessions)
    }

    /// Get a session by ID.
    pub async fn get_session(&self, id: &str) -> Result<StoredSession> {
        let path = self.paths.session_path(id);
        if !path.exists() {
            return Err(StorageError::SessionNotFound(id.to_string()));
        }
        self.load_session_from_path(&path).await
    }

    /// Get a session by ID synchronously.
    pub fn get_session_sync(&self, id: &str) -> Result<StoredSession> {
        let path = self.paths.session_path(id);
        if !path.exists() {
            return Err(StorageError::SessionNotFound(id.to_string()));
        }
        self.load_session_from_path_sync(&path)
    }

    /// Save a session to disk.
    pub async fn save_session(&self, session: &StoredSession) -> Result<()> {
        let path = self.paths.session_path(&session.id);
        let content = serde_json::to_string_pretty(session)?;
        fs::write(&path, content).await?;
        debug!(session_id = %session.id, "Session saved");
        Ok(())
    }

    /// Save a session synchronously.
    pub fn save_session_sync(&self, session: &StoredSession) -> Result<()> {
        let path = self.paths.session_path(&session.id);
        let file = std::fs::File::create(&path)?;
        let writer = BufWriter::new(file);
        serde_json::to_writer_pretty(writer, session)?;
        debug!(session_id = %session.id, "Session saved");
        Ok(())
    }

    /// Delete a session and its history.
    pub async fn delete_session(&self, id: &str) -> Result<()> {
        let session_path = self.paths.session_path(id);
        let history_path = self.paths.history_path(id);

        if session_path.exists() {
            fs::remove_file(&session_path).await?;
        }
        if history_path.exists() {
            fs::remove_file(&history_path).await?;
        }

        info!(session_id = %id, "Session deleted");
        Ok(())
    }

    /// Delete a session synchronously.
    pub fn delete_session_sync(&self, id: &str) -> Result<()> {
        let session_path = self.paths.session_path(id);
        let history_path = self.paths.history_path(id);

        if session_path.exists() {
            std::fs::remove_file(&session_path)?;
        }
        if history_path.exists() {
            std::fs::remove_file(&history_path)?;
        }

        info!(session_id = %id, "Session deleted");
        Ok(())
    }

    /// Update session title.
    pub async fn update_title(&self, id: &str, title: &str) -> Result<()> {
        let mut session = self.get_session(id).await?;
        session.title = Some(title.to_string());
        session.touch();
        self.save_session(&session).await
    }

    /// Touch session (update timestamp).
    pub async fn touch_session(&self, id: &str) -> Result<()> {
        if let Ok(mut session) = self.get_session(id).await {
            session.touch();
            self.save_session(&session).await?;
        }
        Ok(())
    }

    // ========================================================================
    // Message history operations
    // ========================================================================

    /// Append a message to session history (JSONL format).
    ///
    /// This function ensures data durability by calling sync_all() (fsync)
    /// after writing to prevent data loss on crash or forceful termination.
    pub async fn append_message(&self, session_id: &str, message: &StoredMessage) -> Result<()> {
        let path = self.paths.history_path(session_id);
        let json = serde_json::to_string(message)?;

        // Append line to file
        let mut file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .await?;

        use tokio::io::AsyncWriteExt;
        file.write_all(json.as_bytes()).await?;
        file.write_all(b"\n").await?;
        file.flush().await?;

        // Ensure data is durably written to disk (fsync) to prevent data loss on crash
        file.sync_all().await?;

        debug!(session_id = %session_id, message_id = %message.id, "Message appended");
        Ok(())
    }

    /// Append a message synchronously.
    ///
    /// This function ensures data durability by calling sync_all() (fsync)
    /// after writing to prevent data loss on crash or forceful termination.
    pub fn append_message_sync(&self, session_id: &str, message: &StoredMessage) -> Result<()> {
        let path = self.paths.history_path(session_id);
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)?;

        let json = serde_json::to_string(message)?;
        writeln!(file, "{}", json)?;

        // Ensure data is durably written to disk (fsync) to prevent data loss on crash
        file.sync_all()?;

        debug!(session_id = %session_id, message_id = %message.id, "Message appended");
        Ok(())
    }

    /// Read all messages from session history.
    pub async fn get_history(&self, session_id: &str) -> Result<Vec<StoredMessage>> {
        let path = self.paths.history_path(session_id);

        if !path.exists() {
            return Ok(Vec::new());
        }

        let content = fs::read_to_string(&path).await?;
        self.parse_history(&content)
    }

    /// Read history synchronously.
    pub fn get_history_sync(&self, session_id: &str) -> Result<Vec<StoredMessage>> {
        let path = self.paths.history_path(session_id);

        if !path.exists() {
            return Ok(Vec::new());
        }

        let file = std::fs::File::open(&path)?;
        let reader = BufReader::new(file);
        let mut messages = Vec::new();

        for line in reader.lines() {
            let line = line?;
            if !line.trim().is_empty() {
                match serde_json::from_str::<StoredMessage>(&line) {
                    Ok(msg) => messages.push(msg),
                    Err(e) => warn!(error = %e, "Failed to parse message line"),
                }
            }
        }

        Ok(messages)
    }

    // ========================================================================
    // Private helpers
    // ========================================================================

    async fn load_session_from_path(&self, path: &Path) -> Result<StoredSession> {
        let content = fs::read_to_string(path).await?;
        let session: StoredSession = serde_json::from_str(&content)?;
        Ok(session)
    }

    fn load_session_from_path_sync(&self, path: &Path) -> Result<StoredSession> {
        let file = std::fs::File::open(path)?;
        let reader = BufReader::new(file);
        let session: StoredSession = serde_json::from_reader(reader)?;
        Ok(session)
    }

    fn parse_history(&self, content: &str) -> Result<Vec<StoredMessage>> {
        let mut messages = Vec::new();
        for line in content.lines() {
            if !line.trim().is_empty() {
                match serde_json::from_str::<StoredMessage>(line) {
                    Ok(msg) => messages.push(msg),
                    Err(e) => warn!(error = %e, "Failed to parse message line"),
                }
            }
        }
        Ok(messages)
    }
}

impl Default for SessionStorage {
    fn default() -> Self {
        Self::new().expect("Failed to create session storage")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_session_crud() {
        let dir = tempdir().unwrap();
        let paths = CortexPaths::from_root(dir.path().to_path_buf());
        let storage = SessionStorage::with_paths(paths);
        storage.init().await.unwrap();

        // Create and save
        let session = StoredSession::new("gpt-4o", "/test/path");
        let id = session.id.clone();
        storage.save_session(&session).await.unwrap();

        // Get
        let retrieved = storage.get_session(&id).await.unwrap();
        assert_eq!(retrieved.id, id);
        assert_eq!(retrieved.model, "gpt-4o");

        // List
        let sessions = storage.list_sessions().await.unwrap();
        assert_eq!(sessions.len(), 1);

        // Delete
        storage.delete_session(&id).await.unwrap();
        let sessions = storage.list_sessions().await.unwrap();
        assert_eq!(sessions.len(), 0);
    }

    #[tokio::test]
    async fn test_message_history() {
        let dir = tempdir().unwrap();
        let paths = CortexPaths::from_root(dir.path().to_path_buf());
        let storage = SessionStorage::with_paths(paths);
        storage.init().await.unwrap();

        let session_id = "test-session";

        // Append messages
        let msg1 = StoredMessage::user("Hello");
        let msg2 = StoredMessage::assistant("Hi there!");

        storage.append_message(session_id, &msg1).await.unwrap();
        storage.append_message(session_id, &msg2).await.unwrap();

        // Read history
        let history = storage.get_history(session_id).await.unwrap();
        assert_eq!(history.len(), 2);
        assert_eq!(history[0].role, "user");
        assert_eq!(history[1].role, "assistant");
    }
}
