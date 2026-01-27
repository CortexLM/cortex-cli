//! Session storage - metadata and message history persistence.
//!
//! Provides unified storage for:
//! - Session metadata (JSON files)
//! - Message history (JSONL files for append-only efficiency)
//! - Session favorites, tags, and sharing functionality

use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::Path;
use std::time::Duration;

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
    /// Whether this session is marked as favorite.
    #[serde(default)]
    pub is_favorite: bool,
    /// Tags for session organization.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Sharing information.
    #[serde(default)]
    pub share_info: Option<ShareInfo>,
}

/// Information about a shared session.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShareInfo {
    /// Unique share token.
    pub token: String,
    /// Generated share URL.
    pub url: String,
    /// When the share was created.
    pub created_at: i64,
    /// When the share expires (None = never).
    pub expires_at: Option<i64>,
}

impl ShareInfo {
    /// Create a new share info with optional expiration.
    pub fn new(token: String, url: String, expires_in: Option<Duration>) -> Self {
        let now = Utc::now().timestamp();
        Self {
            token,
            url,
            created_at: now,
            expires_at: expires_in.map(|d| now + d.as_secs() as i64),
        }
    }

    /// Check if the share is still valid (not expired).
    pub fn is_valid(&self) -> bool {
        match self.expires_at {
            Some(expires) => Utc::now().timestamp() < expires,
            None => true, // No expiration means always valid
        }
    }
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
            is_favorite: false,
            tags: Vec::new(),
            share_info: None,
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
            is_favorite: false,
            tags: Vec::new(),
            share_info: None,
        }
    }

    /// Update the timestamp to now.
    pub fn touch(&mut self) {
        self.updated_at = Utc::now().timestamp();
    }

    /// Toggle the favorite status.
    pub fn toggle_favorite(&mut self) -> bool {
        self.is_favorite = !self.is_favorite;
        self.touch();
        self.is_favorite
    }

    /// Set the favorite status explicitly.
    pub fn set_favorite(&mut self, favorite: bool) {
        self.is_favorite = favorite;
        self.touch();
    }

    /// Add a tag to the session.
    pub fn add_tag(&mut self, tag: impl Into<String>) {
        let tag = tag.into();
        if !self.tags.contains(&tag) {
            self.tags.push(tag);
            self.touch();
        }
    }

    /// Remove a tag from the session.
    pub fn remove_tag(&mut self, tag: &str) -> bool {
        if let Some(pos) = self.tags.iter().position(|t| t == tag) {
            self.tags.remove(pos);
            self.touch();
            true
        } else {
            false
        }
    }

    /// Check if the session has a specific tag.
    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags.iter().any(|t| t == tag)
    }

    /// Set share information for the session.
    pub fn set_share(&mut self, token: String, url: String, expires_in: Option<Duration>) {
        self.share_info = Some(ShareInfo::new(token, url, expires_in));
        self.touch();
    }

    /// Remove share information.
    pub fn unshare(&mut self) {
        self.share_info = None;
        self.touch();
    }

    /// Check if the session has a valid share.
    pub fn has_valid_share(&self) -> bool {
        self.share_info.as_ref().is_some_and(|s| s.is_valid())
    }

    /// Get the share URL if valid.
    pub fn share_url(&self) -> Option<&str> {
        self.share_info
            .as_ref()
            .filter(|s| s.is_valid())
            .map(|s| s.url.as_str())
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
    /// Whether this session is marked as favorite.
    #[serde(default)]
    pub is_favorite: bool,
    /// Tags for session organization.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Whether the session has a valid share link.
    #[serde(default)]
    pub is_shared: bool,
}

impl From<StoredSession> for SessionSummary {
    fn from(session: StoredSession) -> Self {
        let is_shared = session.has_valid_share();
        Self {
            id: session.id,
            title: session.title,
            model: session.model,
            cwd: session.cwd,
            created_at: session.created_at,
            updated_at: session.updated_at,
            is_favorite: session.is_favorite,
            tags: session.tags,
            is_shared,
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

// ============================================================================
// Session Query System
// ============================================================================

/// Sort order for session queries.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SessionSort {
    /// Sort by updated timestamp, newest first (default).
    #[default]
    UpdatedDesc,
    /// Sort by updated timestamp, oldest first.
    UpdatedAsc,
    /// Sort by created timestamp, newest first.
    CreatedDesc,
    /// Sort by created timestamp, oldest first.
    CreatedAsc,
    /// Sort by title alphabetically.
    TitleAsc,
}

/// Query/filter for sessions.
#[derive(Debug, Clone, Default)]
pub struct SessionQuery {
    /// Text search in title or id.
    pub search: Option<String>,
    /// Filter by favorites only.
    pub favorites_only: bool,
    /// Filter by specific tags (any match).
    pub tags: Vec<String>,
    /// Filter by sessions updated after this timestamp.
    pub from_timestamp: Option<i64>,
    /// Filter by sessions updated before this timestamp.
    pub to_timestamp: Option<i64>,
    /// Filter by working directory.
    pub cwd: Option<String>,
    /// Maximum number of results.
    pub limit: Option<usize>,
    /// Offset for pagination.
    pub offset: usize,
    /// Sort order.
    pub sort: SessionSort,
}

impl SessionQuery {
    /// Create a new empty query.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set text search filter.
    pub fn search(mut self, query: impl Into<String>) -> Self {
        self.search = Some(query.into());
        self
    }

    /// Filter by favorites only.
    pub fn favorites(mut self) -> Self {
        self.favorites_only = true;
        self
    }

    /// Add a tag filter.
    pub fn with_tag(mut self, tag: impl Into<String>) -> Self {
        self.tags.push(tag.into());
        self
    }

    /// Filter by sessions updated after this timestamp.
    pub fn from(mut self, timestamp: i64) -> Self {
        self.from_timestamp = Some(timestamp);
        self
    }

    /// Filter by sessions updated before this timestamp.
    pub fn to(mut self, timestamp: i64) -> Self {
        self.to_timestamp = Some(timestamp);
        self
    }

    /// Filter by sessions from today.
    pub fn today(self) -> Self {
        let now = Utc::now();
        let start_of_day = now
            .date_naive()
            .and_hms_opt(0, 0, 0)
            .unwrap()
            .and_utc()
            .timestamp();
        self.from(start_of_day)
    }

    /// Filter by sessions from this week.
    pub fn this_week(self) -> Self {
        let now = Utc::now();
        let week_ago = now - chrono::Duration::days(7);
        self.from(week_ago.timestamp())
    }

    /// Filter by sessions from this month.
    pub fn this_month(self) -> Self {
        let now = Utc::now();
        let month_ago = now - chrono::Duration::days(30);
        self.from(month_ago.timestamp())
    }

    /// Filter by sessions from the last N days.
    pub fn last_days(self, days: u32) -> Self {
        let now = Utc::now();
        let cutoff = now - chrono::Duration::days(days as i64);
        self.from(cutoff.timestamp())
    }

    /// Filter by working directory.
    pub fn in_directory(mut self, cwd: impl Into<String>) -> Self {
        self.cwd = Some(cwd.into());
        self
    }

    /// Set maximum results.
    pub fn limit(mut self, n: usize) -> Self {
        self.limit = Some(n);
        self
    }

    /// Set offset for pagination.
    pub fn offset(mut self, n: usize) -> Self {
        self.offset = n;
        self
    }

    /// Set sort order.
    pub fn sort_by(mut self, sort: SessionSort) -> Self {
        self.sort = sort;
        self
    }

    /// Check if a session matches this query.
    pub fn matches(&self, session: &SessionSummary) -> bool {
        // Favorites filter
        if self.favorites_only && !session.is_favorite {
            return false;
        }

        // Tags filter (any match)
        if !self.tags.is_empty() && !self.tags.iter().any(|t| session.tags.contains(t)) {
            return false;
        }

        // Date range filters
        if let Some(from) = self.from_timestamp {
            if session.updated_at < from {
                return false;
            }
        }

        if let Some(to) = self.to_timestamp {
            if session.updated_at > to {
                return false;
            }
        }

        // Working directory filter
        if let Some(ref cwd) = self.cwd {
            if &session.cwd != cwd {
                return false;
            }
        }

        // Text search
        if let Some(ref search) = self.search {
            let search_lower = search.to_lowercase();
            let title_matches = session
                .title
                .as_ref()
                .is_some_and(|t| t.to_lowercase().contains(&search_lower));
            let id_matches = session.id.to_lowercase().contains(&search_lower);

            if !title_matches && !id_matches {
                return false;
            }
        }

        true
    }

    /// Apply sorting to a list of sessions.
    pub fn apply_sort(&self, sessions: &mut [SessionSummary]) {
        match self.sort {
            SessionSort::UpdatedDesc => sessions.sort_by(|a, b| b.updated_at.cmp(&a.updated_at)),
            SessionSort::UpdatedAsc => sessions.sort_by(|a, b| a.updated_at.cmp(&b.updated_at)),
            SessionSort::CreatedDesc => sessions.sort_by(|a, b| b.created_at.cmp(&a.created_at)),
            SessionSort::CreatedAsc => sessions.sort_by(|a, b| a.created_at.cmp(&b.created_at)),
            SessionSort::TitleAsc => sessions.sort_by(|a, b| {
                a.title
                    .as_deref()
                    .unwrap_or("")
                    .cmp(b.title.as_deref().unwrap_or(""))
            }),
        }
    }

    /// Apply offset and limit to a list of sessions.
    pub fn apply_pagination(&self, sessions: Vec<SessionSummary>) -> Vec<SessionSummary> {
        sessions
            .into_iter()
            .skip(self.offset)
            .take(self.limit.unwrap_or(usize::MAX))
            .collect()
    }
}

// ============================================================================
// Extended SessionStorage methods for favorites, tags, sharing, and queries
// ============================================================================

impl SessionStorage {
    /// Query sessions with filters.
    pub async fn query_sessions(&self, query: &SessionQuery) -> Result<Vec<SessionSummary>> {
        let all_sessions = self.list_sessions().await?;

        // Filter sessions
        let mut filtered: Vec<_> = all_sessions
            .into_iter()
            .filter(|s| query.matches(s))
            .collect();

        // Sort
        query.apply_sort(&mut filtered);

        // Apply pagination
        Ok(query.apply_pagination(filtered))
    }

    /// Query sessions synchronously.
    pub fn query_sessions_sync(&self, query: &SessionQuery) -> Result<Vec<SessionSummary>> {
        let all_sessions = self.list_sessions_sync()?;

        // Filter sessions
        let mut filtered: Vec<_> = all_sessions
            .into_iter()
            .filter(|s| query.matches(s))
            .collect();

        // Sort
        query.apply_sort(&mut filtered);

        // Apply pagination
        Ok(query.apply_pagination(filtered))
    }

    /// Toggle favorite status for a session.
    pub async fn toggle_favorite(&self, id: &str) -> Result<bool> {
        let mut session = self.get_session(id).await?;
        let new_status = session.toggle_favorite();
        self.save_session(&session).await?;
        info!(session_id = %id, is_favorite = new_status, "Toggled favorite status");
        Ok(new_status)
    }

    /// Toggle favorite synchronously.
    pub fn toggle_favorite_sync(&self, id: &str) -> Result<bool> {
        let mut session = self.get_session_sync(id)?;
        let new_status = session.toggle_favorite();
        self.save_session_sync(&session)?;
        info!(session_id = %id, is_favorite = new_status, "Toggled favorite status");
        Ok(new_status)
    }

    /// Add a tag to a session.
    pub async fn add_tag(&self, id: &str, tag: &str) -> Result<()> {
        let mut session = self.get_session(id).await?;
        session.add_tag(tag);
        self.save_session(&session).await?;
        debug!(session_id = %id, tag = tag, "Added tag to session");
        Ok(())
    }

    /// Remove a tag from a session.
    pub async fn remove_tag(&self, id: &str, tag: &str) -> Result<bool> {
        let mut session = self.get_session(id).await?;
        let removed = session.remove_tag(tag);
        if removed {
            self.save_session(&session).await?;
            debug!(session_id = %id, tag = tag, "Removed tag from session");
        }
        Ok(removed)
    }

    /// Create a share link for a session.
    ///
    /// Generates a secure token and constructs a share URL.
    /// The share can optionally expire after a specified duration.
    pub async fn share_session(&self, id: &str, expires_in: Option<Duration>) -> Result<ShareInfo> {
        let mut session = self.get_session(id).await?;

        // Generate a secure token
        let token = generate_share_token();
        let url = format!("https://cortex.ai/share/{}", token);

        session.set_share(token.clone(), url.clone(), expires_in);
        self.save_session(&session).await?;

        let share_info = session.share_info.clone().unwrap();
        info!(session_id = %id, share_token = %token, "Created share link");
        Ok(share_info)
    }

    /// Remove share link from a session.
    pub async fn unshare_session(&self, id: &str) -> Result<()> {
        let mut session = self.get_session(id).await?;
        session.unshare();
        self.save_session(&session).await?;
        info!(session_id = %id, "Removed share link");
        Ok(())
    }

    /// Get share info for a session if it exists and is valid.
    pub async fn get_share_info(&self, id: &str) -> Result<Option<ShareInfo>> {
        let session = self.get_session(id).await?;
        Ok(session.share_info.filter(|s| s.is_valid()))
    }

    /// List favorite sessions.
    pub async fn list_favorites(&self) -> Result<Vec<SessionSummary>> {
        self.query_sessions(&SessionQuery::new().favorites()).await
    }

    /// List sessions with a specific tag.
    pub async fn list_by_tag(&self, tag: &str) -> Result<Vec<SessionSummary>> {
        self.query_sessions(&SessionQuery::new().with_tag(tag))
            .await
    }
}

/// Generate a cryptographically secure share token.
fn generate_share_token() -> String {
    // Use UUID v4 which provides cryptographic randomness
    Uuid::new_v4().to_string().replace("-", "")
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

    #[tokio::test]
    async fn test_favorites() {
        let dir = tempdir().unwrap();
        let paths = CortexPaths::from_root(dir.path().to_path_buf());
        let storage = SessionStorage::with_paths(paths);
        storage.init().await.unwrap();

        // Create and save a session
        let session = StoredSession::new("gpt-4o", "/test/path");
        let id = session.id.clone();
        storage.save_session(&session).await.unwrap();

        // Initial state should not be favorite
        let retrieved = storage.get_session(&id).await.unwrap();
        assert!(!retrieved.is_favorite);

        // Toggle favorite on
        let is_fav = storage.toggle_favorite(&id).await.unwrap();
        assert!(is_fav);

        let retrieved = storage.get_session(&id).await.unwrap();
        assert!(retrieved.is_favorite);

        // Toggle favorite off
        let is_fav = storage.toggle_favorite(&id).await.unwrap();
        assert!(!is_fav);

        let retrieved = storage.get_session(&id).await.unwrap();
        assert!(!retrieved.is_favorite);
    }

    #[tokio::test]
    async fn test_tags() {
        let dir = tempdir().unwrap();
        let paths = CortexPaths::from_root(dir.path().to_path_buf());
        let storage = SessionStorage::with_paths(paths);
        storage.init().await.unwrap();

        let mut session = StoredSession::new("gpt-4o", "/test/path");
        let id = session.id.clone();

        // Add tags
        session.add_tag("project-a");
        session.add_tag("important");
        assert_eq!(session.tags.len(), 2);
        assert!(session.has_tag("project-a"));
        assert!(session.has_tag("important"));

        // Try to add duplicate tag
        session.add_tag("project-a");
        assert_eq!(session.tags.len(), 2);

        // Remove tag
        assert!(session.remove_tag("important"));
        assert_eq!(session.tags.len(), 1);
        assert!(!session.has_tag("important"));

        // Remove non-existent tag
        assert!(!session.remove_tag("nonexistent"));

        storage.save_session(&session).await.unwrap();
        let retrieved = storage.get_session(&id).await.unwrap();
        assert_eq!(retrieved.tags, vec!["project-a"]);
    }

    #[tokio::test]
    async fn test_sharing() {
        let dir = tempdir().unwrap();
        let paths = CortexPaths::from_root(dir.path().to_path_buf());
        let storage = SessionStorage::with_paths(paths);
        storage.init().await.unwrap();

        let session = StoredSession::new("gpt-4o", "/test/path");
        let id = session.id.clone();
        storage.save_session(&session).await.unwrap();

        // Create share with 1 hour expiration
        let share_info = storage
            .share_session(&id, Some(Duration::from_secs(3600)))
            .await
            .unwrap();

        assert!(!share_info.token.is_empty());
        assert!(share_info.url.contains(&share_info.token));
        assert!(share_info.is_valid());

        // Verify the session has the share info
        let retrieved = storage.get_session(&id).await.unwrap();
        assert!(retrieved.has_valid_share());
        assert!(retrieved.share_url().is_some());

        // Unshare
        storage.unshare_session(&id).await.unwrap();
        let retrieved = storage.get_session(&id).await.unwrap();
        assert!(!retrieved.has_valid_share());
        assert!(retrieved.share_url().is_none());
    }

    #[test]
    fn test_session_query_favorites_filter() {
        let query = SessionQuery::new().favorites();

        let fav = SessionSummary {
            id: "1".to_string(),
            title: None,
            model: "gpt-4o".to_string(),
            cwd: "/test".to_string(),
            created_at: 0,
            updated_at: 0,
            is_favorite: true,
            tags: vec![],
            is_shared: false,
        };

        let not_fav = SessionSummary {
            is_favorite: false,
            ..fav.clone()
        };

        assert!(query.matches(&fav));
        assert!(!query.matches(&not_fav));
    }

    #[test]
    fn test_session_query_tags_filter() {
        let query = SessionQuery::new().with_tag("important");

        let with_tag = SessionSummary {
            id: "1".to_string(),
            title: None,
            model: "gpt-4o".to_string(),
            cwd: "/test".to_string(),
            created_at: 0,
            updated_at: 0,
            is_favorite: false,
            tags: vec!["important".to_string(), "other".to_string()],
            is_shared: false,
        };

        let without_tag = SessionSummary {
            tags: vec!["other".to_string()],
            ..with_tag.clone()
        };

        assert!(query.matches(&with_tag));
        assert!(!query.matches(&without_tag));
    }

    #[test]
    fn test_session_query_date_filter() {
        let now = Utc::now().timestamp();
        let week_ago = now - 7 * 24 * 60 * 60;
        let month_ago = now - 30 * 24 * 60 * 60;

        let query = SessionQuery::new().from(week_ago);

        let recent = SessionSummary {
            id: "1".to_string(),
            title: None,
            model: "gpt-4o".to_string(),
            cwd: "/test".to_string(),
            created_at: now,
            updated_at: now - 3 * 24 * 60 * 60, // 3 days ago
            is_favorite: false,
            tags: vec![],
            is_shared: false,
        };

        let old = SessionSummary {
            updated_at: month_ago - 1000, // More than a month ago
            ..recent.clone()
        };

        assert!(query.matches(&recent));
        assert!(!query.matches(&old));
    }

    #[test]
    fn test_session_query_search() {
        let query = SessionQuery::new().search("test");

        let matching_title = SessionSummary {
            id: "abc123".to_string(),
            title: Some("Test Session".to_string()),
            model: "gpt-4o".to_string(),
            cwd: "/project".to_string(),
            created_at: 0,
            updated_at: 0,
            is_favorite: false,
            tags: vec![],
            is_shared: false,
        };

        let matching_id = SessionSummary {
            id: "test-session-1".to_string(),
            title: Some("Other".to_string()),
            ..matching_title.clone()
        };

        let not_matching = SessionSummary {
            id: "abc123".to_string(),
            title: Some("Other".to_string()),
            ..matching_title.clone()
        };

        assert!(query.matches(&matching_title));
        assert!(query.matches(&matching_id));
        assert!(!query.matches(&not_matching));
    }

    #[tokio::test]
    async fn test_query_sessions() {
        let dir = tempdir().unwrap();
        let paths = CortexPaths::from_root(dir.path().to_path_buf());
        let storage = SessionStorage::with_paths(paths);
        storage.init().await.unwrap();

        // Create sessions
        let mut session1 = StoredSession::new("gpt-4o", "/test/path");
        session1.title = Some("Favorite Session".to_string());
        session1.is_favorite = true;
        storage.save_session(&session1).await.unwrap();

        let mut session2 = StoredSession::new("claude", "/other/path");
        session2.title = Some("Normal Session".to_string());
        storage.save_session(&session2).await.unwrap();

        // Query all
        let all = storage.query_sessions(&SessionQuery::new()).await.unwrap();
        assert_eq!(all.len(), 2);

        // Query favorites only
        let favorites = storage
            .query_sessions(&SessionQuery::new().favorites())
            .await
            .unwrap();
        assert_eq!(favorites.len(), 1);
        assert_eq!(favorites[0].title, Some("Favorite Session".to_string()));

        // Query with limit
        let limited = storage
            .query_sessions(&SessionQuery::new().limit(1))
            .await
            .unwrap();
        assert_eq!(limited.len(), 1);
    }
}
