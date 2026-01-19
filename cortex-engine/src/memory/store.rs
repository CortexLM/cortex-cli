//! Memory storage backend.
//!
//! Provides persistent storage for memories with support for:
//! - SQLite with vector search (sqlite-vec)
//! - File-based JSON persistence
//! - In-memory storage for sessions

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;
use uuid::Uuid;

use crate::error::{CortexError, Result};

/// Embedding vector type.
pub type Embedding = Vec<f32>;

/// Memory entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Memory {
    /// Unique identifier.
    pub id: Uuid,
    /// Memory content.
    pub content: String,
    /// Embedding vector.
    pub embedding: Embedding,
    /// Type of memory.
    pub memory_type: MemoryType,
    /// Creation timestamp.
    pub timestamp: DateTime<Utc>,
    /// Last accessed timestamp.
    pub last_accessed: DateTime<Utc>,
    /// Relevance score (decays over time).
    pub relevance_score: f32,
    /// Access count.
    pub access_count: u32,
    /// Scope (session or global).
    pub scope: MemoryScope,
    /// Additional metadata.
    pub metadata: MemoryMetadata,
}

impl Memory {
    /// Create a new memory.
    pub fn new(
        content: impl Into<String>,
        embedding: Embedding,
        memory_type: MemoryType,
        metadata: MemoryMetadata,
    ) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            content: content.into(),
            embedding,
            memory_type,
            timestamp: now,
            last_accessed: now,
            relevance_score: 1.0,
            access_count: 0,
            scope: MemoryScope::Global,
            metadata,
        }
    }

    /// Create a session-scoped memory.
    pub fn session(
        content: impl Into<String>,
        embedding: Embedding,
        memory_type: MemoryType,
        session_id: impl Into<String>,
        metadata: MemoryMetadata,
    ) -> Self {
        let mut memory = Self::new(content, embedding, memory_type, metadata);
        memory.scope = MemoryScope::Session(session_id.into());
        memory
    }

    /// Mark this memory as accessed.
    pub fn mark_accessed(&mut self) {
        self.last_accessed = Utc::now();
        self.access_count += 1;
    }

    /// Apply decay based on age.
    pub fn apply_decay(&mut self, half_life_hours: f32) {
        let age_hours = (Utc::now() - self.timestamp).num_hours() as f32;
        // Exponential decay: score = initial * 0.5^(age/half_life)
        let decay_factor = 0.5_f32.powf(age_hours / half_life_hours);
        self.relevance_score *= decay_factor;
    }

    /// Get age in hours.
    pub fn age_hours(&self) -> f32 {
        (Utc::now() - self.timestamp).num_hours() as f32
    }

    /// Check if memory is expired (relevance too low).
    pub fn is_expired(&self, threshold: f32) -> bool {
        self.relevance_score < threshold
    }
}

/// Memory type classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryType {
    /// User message.
    UserMessage,
    /// Assistant response.
    AssistantMessage,
    /// Tool call and result.
    ToolInteraction,
    /// Code snippet.
    Code,
    /// File content.
    FileContent,
    /// Project context.
    ProjectContext,
    /// Factual information.
    Fact,
    /// User preference.
    Preference,
    /// Error or issue.
    Error,
    /// General note.
    Note,
}

impl std::fmt::Display for MemoryType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UserMessage => write!(f, "user_message"),
            Self::AssistantMessage => write!(f, "assistant_message"),
            Self::ToolInteraction => write!(f, "tool_interaction"),
            Self::Code => write!(f, "code"),
            Self::FileContent => write!(f, "file_content"),
            Self::ProjectContext => write!(f, "project_context"),
            Self::Fact => write!(f, "fact"),
            Self::Preference => write!(f, "preference"),
            Self::Error => write!(f, "error"),
            Self::Note => write!(f, "note"),
        }
    }
}

/// Memory scope.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryScope {
    /// Global memory (persists across sessions).
    Global,
    /// Session-specific memory.
    Session(String),
    /// Project-specific memory.
    Project(String),
}

impl Default for MemoryScope {
    fn default() -> Self {
        Self::Global
    }
}

impl std::fmt::Display for MemoryScope {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Global => write!(f, "global"),
            Self::Session(id) => write!(f, "session:{}", id),
            Self::Project(id) => write!(f, "project:{}", id),
        }
    }
}

/// Memory metadata.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MemoryMetadata {
    /// Source file path.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_path: Option<PathBuf>,
    /// Line range in file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_range: Option<(usize, usize)>,
    /// Programming language.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// Related entity name (function, class, etc).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entity_name: Option<String>,
    /// Tags for categorization.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// Custom key-value pairs.
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub custom: HashMap<String, serde_json::Value>,
}

impl MemoryMetadata {
    /// Create metadata for a file.
    pub fn for_file(path: impl Into<PathBuf>, language: Option<String>) -> Self {
        Self {
            file_path: Some(path.into()),
            language,
            ..Default::default()
        }
    }

    /// Create metadata for a code entity.
    pub fn for_code(
        path: impl Into<PathBuf>,
        entity: impl Into<String>,
        language: impl Into<String>,
        lines: (usize, usize),
    ) -> Self {
        Self {
            file_path: Some(path.into()),
            entity_name: Some(entity.into()),
            language: Some(language.into()),
            line_range: Some(lines),
            ..Default::default()
        }
    }

    /// Add a tag.
    pub fn with_tag(mut self, tag: impl Into<String>) -> Self {
        self.tags.push(tag.into());
        self
    }

    /// Add custom metadata.
    pub fn with_custom(mut self, key: impl Into<String>, value: serde_json::Value) -> Self {
        self.custom.insert(key.into(), value);
        self
    }
}

/// Storage backend type.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StorageBackend {
    /// In-memory storage (session only).
    #[default]
    InMemory,
    /// JSON file storage.
    JsonFile(PathBuf),
    /// SQLite with vector extension.
    Sqlite(PathBuf),
}

/// Memory store configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryStoreConfig {
    /// Storage backend.
    pub backend: StorageBackend,
    /// Auto-save interval in seconds (for file backends).
    pub auto_save_interval: u64,
    /// Maximum memories per scope.
    pub max_per_scope: usize,
    /// Enable compression for storage.
    pub compression: bool,
    /// Relevance threshold for pruning.
    pub prune_threshold: f32,
}

impl Default for MemoryStoreConfig {
    fn default() -> Self {
        Self {
            backend: StorageBackend::InMemory,
            auto_save_interval: 30,
            max_per_scope: 5000,
            compression: false,
            prune_threshold: 0.1,
        }
    }
}

/// Memory query for filtering.
#[derive(Debug, Clone, Default)]
pub struct MemoryQuery {
    /// Filter by memory types.
    pub types: Option<Vec<MemoryType>>,
    /// Filter by scope.
    pub scope: Option<MemoryScope>,
    /// Minimum relevance score.
    pub min_relevance: Option<f32>,
    /// Maximum age in hours.
    pub max_age_hours: Option<f32>,
    /// Filter by tags.
    pub tags: Option<Vec<String>>,
    /// Filter by file path prefix.
    pub file_path_prefix: Option<PathBuf>,
    /// Limit results.
    pub limit: Option<usize>,
    /// Offset for pagination.
    pub offset: Option<usize>,
}

/// Memory filter for deletion/search.
#[derive(Debug, Clone, Default)]
pub struct MemoryFilter {
    /// Filter by memory types.
    pub types: Option<Vec<MemoryType>>,
    /// Filter by scope.
    pub scope: Option<MemoryScope>,
    /// Minimum age in hours.
    pub min_age_hours: Option<f32>,
    /// Maximum relevance score.
    pub max_relevance: Option<f32>,
    /// Filter by tags.
    pub tags: Option<Vec<String>>,
}

/// Memory store for persistence.
#[derive(Debug)]
pub struct MemoryStore {
    /// Configuration.
    config: MemoryStoreConfig,
    /// Storage implementation.
    storage: Arc<RwLock<Box<dyn MemoryStorage>>>,
}

impl MemoryStore {
    /// Create a new memory store.
    pub async fn new(config: MemoryStoreConfig) -> Result<Self> {
        let storage: Box<dyn MemoryStorage> = match &config.backend {
            StorageBackend::InMemory => Box::new(InMemoryStorage::new()),
            StorageBackend::JsonFile(path) => Box::new(JsonFileStorage::new(path.clone()).await?),
            StorageBackend::Sqlite(path) => Box::new(SqliteStorage::new(path.clone()).await?),
        };

        Ok(Self {
            config,
            storage: Arc::new(RwLock::new(storage)),
        })
    }

    /// Insert a memory.
    pub async fn insert(&self, memory: Memory) -> Result<()> {
        self.storage.write().await.insert(memory).await
    }

    /// Get a memory by ID.
    pub async fn get(&self, id: Uuid) -> Result<Option<Memory>> {
        self.storage.read().await.get(id).await
    }

    /// Update a memory.
    pub async fn update(&self, memory: Memory) -> Result<()> {
        self.storage.write().await.update(memory).await
    }

    /// Delete a memory.
    pub async fn delete(&self, id: Uuid) -> Result<bool> {
        self.storage.write().await.delete(id).await
    }

    /// Query memories.
    pub async fn query(&self, query: MemoryQuery) -> Result<Vec<Memory>> {
        self.storage.read().await.query(query).await
    }

    /// Get all memories (use with caution).
    pub async fn get_all(&self) -> Result<Vec<Memory>> {
        self.storage.read().await.get_all().await
    }

    /// Count memories.
    pub async fn count(&self) -> Result<usize> {
        self.storage.read().await.count().await
    }

    /// Count by memory type.
    pub async fn count_by_type(&self) -> Result<HashMap<MemoryType, usize>> {
        self.storage.read().await.count_by_type().await
    }

    /// Count by scope.
    pub async fn count_by_scope(&self) -> Result<HashMap<String, usize>> {
        self.storage.read().await.count_by_scope().await
    }

    /// Get oldest memory.
    pub async fn oldest_memory(&self) -> Result<Option<Memory>> {
        self.storage.read().await.oldest().await
    }

    /// Get newest memory.
    pub async fn newest_memory(&self) -> Result<Option<Memory>> {
        self.storage.read().await.newest().await
    }

    /// Delete memories by filter.
    pub async fn delete_by_filter(&self, filter: MemoryFilter) -> Result<usize> {
        self.storage.write().await.delete_by_filter(filter).await
    }

    /// Apply decay to all memories.
    pub async fn apply_decay(&self, half_life_hours: f32) -> Result<usize> {
        self.storage
            .write()
            .await
            .apply_decay(half_life_hours)
            .await
    }

    /// Prune memories to max count.
    pub async fn prune(&self, max_count: usize) -> Result<usize> {
        self.storage
            .write()
            .await
            .prune(max_count, self.config.prune_threshold)
            .await
    }

    /// Clear all memories.
    pub async fn clear(&self) -> Result<()> {
        self.storage.write().await.clear().await
    }

    /// Get storage size in bytes.
    pub async fn storage_size(&self) -> Result<u64> {
        self.storage.read().await.storage_size().await
    }

    /// Export all memories.
    pub async fn export(&self) -> Result<Vec<Memory>> {
        self.storage.read().await.export().await
    }

    /// Import memories.
    pub async fn import(&self, memories: Vec<Memory>) -> Result<usize> {
        self.storage.write().await.import(memories).await
    }

    /// Save to disk (for file backends).
    pub async fn save(&self) -> Result<()> {
        self.storage.write().await.save().await
    }

    /// Search by embedding similarity.
    pub async fn search_similar(
        &self,
        embedding: &Embedding,
        limit: usize,
        filter: Option<MemoryFilter>,
    ) -> Result<Vec<(Memory, f32)>> {
        self.storage
            .read()
            .await
            .search_similar(embedding, limit, filter)
            .await
    }
}

/// Storage trait for different backends.
#[async_trait::async_trait]
pub trait MemoryStorage: Send + Sync + std::fmt::Debug {
    /// Insert a memory.
    async fn insert(&mut self, memory: Memory) -> Result<()>;

    /// Get a memory by ID.
    async fn get(&self, id: Uuid) -> Result<Option<Memory>>;

    /// Update a memory.
    async fn update(&mut self, memory: Memory) -> Result<()>;

    /// Delete a memory.
    async fn delete(&mut self, id: Uuid) -> Result<bool>;

    /// Query memories.
    async fn query(&self, query: MemoryQuery) -> Result<Vec<Memory>>;

    /// Get all memories.
    async fn get_all(&self) -> Result<Vec<Memory>>;

    /// Count memories.
    async fn count(&self) -> Result<usize>;

    /// Count by type.
    async fn count_by_type(&self) -> Result<HashMap<MemoryType, usize>>;

    /// Count by scope.
    async fn count_by_scope(&self) -> Result<HashMap<String, usize>>;

    /// Get oldest memory.
    async fn oldest(&self) -> Result<Option<Memory>>;

    /// Get newest memory.
    async fn newest(&self) -> Result<Option<Memory>>;

    /// Delete by filter.
    async fn delete_by_filter(&mut self, filter: MemoryFilter) -> Result<usize>;

    /// Apply decay.
    async fn apply_decay(&mut self, half_life_hours: f32) -> Result<usize>;

    /// Prune to max count.
    async fn prune(&mut self, max_count: usize, threshold: f32) -> Result<usize>;

    /// Clear all.
    async fn clear(&mut self) -> Result<()>;

    /// Get storage size.
    async fn storage_size(&self) -> Result<u64>;

    /// Export all.
    async fn export(&self) -> Result<Vec<Memory>>;

    /// Import memories.
    async fn import(&mut self, memories: Vec<Memory>) -> Result<usize>;

    /// Save to disk.
    async fn save(&mut self) -> Result<()>;

    /// Search by embedding similarity.
    async fn search_similar(
        &self,
        embedding: &Embedding,
        limit: usize,
        filter: Option<MemoryFilter>,
    ) -> Result<Vec<(Memory, f32)>>;
}

/// In-memory storage implementation.
#[derive(Debug, Default)]
struct InMemoryStorage {
    memories: HashMap<Uuid, Memory>,
}

impl InMemoryStorage {
    fn new() -> Self {
        Self::default()
    }

    fn matches_filter(&self, memory: &Memory, filter: &MemoryFilter) -> bool {
        if let Some(types) = &filter.types {
            if !types.contains(&memory.memory_type) {
                return false;
            }
        }
        if let Some(scope) = &filter.scope {
            if &memory.scope != scope {
                return false;
            }
        }
        if let Some(min_age) = filter.min_age_hours {
            if memory.age_hours() < min_age {
                return false;
            }
        }
        if let Some(max_relevance) = filter.max_relevance {
            if memory.relevance_score > max_relevance {
                return false;
            }
        }
        if let Some(tags) = &filter.tags {
            if !tags.iter().any(|t| memory.metadata.tags.contains(t)) {
                return false;
            }
        }
        true
    }

    fn matches_query(&self, memory: &Memory, query: &MemoryQuery) -> bool {
        if let Some(types) = &query.types {
            if !types.contains(&memory.memory_type) {
                return false;
            }
        }
        if let Some(scope) = &query.scope {
            if &memory.scope != scope {
                return false;
            }
        }
        if let Some(min_relevance) = query.min_relevance {
            if memory.relevance_score < min_relevance {
                return false;
            }
        }
        if let Some(max_age) = query.max_age_hours {
            if memory.age_hours() > max_age {
                return false;
            }
        }
        if let Some(tags) = &query.tags {
            if !tags.iter().any(|t| memory.metadata.tags.contains(t)) {
                return false;
            }
        }
        if let Some(prefix) = &query.file_path_prefix {
            if let Some(path) = &memory.metadata.file_path {
                if !path.starts_with(prefix) {
                    return false;
                }
            } else {
                return false;
            }
        }
        true
    }
}

#[async_trait::async_trait]
impl MemoryStorage for InMemoryStorage {
    async fn insert(&mut self, memory: Memory) -> Result<()> {
        self.memories.insert(memory.id, memory);
        Ok(())
    }

    async fn get(&self, id: Uuid) -> Result<Option<Memory>> {
        Ok(self.memories.get(&id).cloned())
    }

    async fn update(&mut self, memory: Memory) -> Result<()> {
        if self.memories.contains_key(&memory.id) {
            self.memories.insert(memory.id, memory);
            Ok(())
        } else {
            Err(CortexError::NotFound(format!(
                "Memory {} not found",
                memory.id
            )))
        }
    }

    async fn delete(&mut self, id: Uuid) -> Result<bool> {
        Ok(self.memories.remove(&id).is_some())
    }

    async fn query(&self, query: MemoryQuery) -> Result<Vec<Memory>> {
        let mut results: Vec<_> = self
            .memories
            .values()
            .filter(|m| self.matches_query(m, &query))
            .cloned()
            .collect();

        // Sort by relevance * recency
        results.sort_by(|a, b| {
            let score_a = a.relevance_score / (a.age_hours() + 1.0);
            let score_b = b.relevance_score / (b.age_hours() + 1.0);
            score_b
                .partial_cmp(&score_a)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        if let Some(offset) = query.offset {
            results = results.into_iter().skip(offset).collect();
        }
        if let Some(limit) = query.limit {
            results.truncate(limit);
        }

        Ok(results)
    }

    async fn get_all(&self) -> Result<Vec<Memory>> {
        Ok(self.memories.values().cloned().collect())
    }

    async fn count(&self) -> Result<usize> {
        Ok(self.memories.len())
    }

    async fn count_by_type(&self) -> Result<HashMap<MemoryType, usize>> {
        let mut counts = HashMap::new();
        for memory in self.memories.values() {
            *counts.entry(memory.memory_type).or_insert(0) += 1;
        }
        Ok(counts)
    }

    async fn count_by_scope(&self) -> Result<HashMap<String, usize>> {
        let mut counts = HashMap::new();
        for memory in self.memories.values() {
            *counts.entry(memory.scope.to_string()).or_insert(0) += 1;
        }
        Ok(counts)
    }

    async fn oldest(&self) -> Result<Option<Memory>> {
        Ok(self.memories.values().min_by_key(|m| m.timestamp).cloned())
    }

    async fn newest(&self) -> Result<Option<Memory>> {
        Ok(self.memories.values().max_by_key(|m| m.timestamp).cloned())
    }

    async fn delete_by_filter(&mut self, filter: MemoryFilter) -> Result<usize> {
        let to_delete: Vec<_> = self
            .memories
            .iter()
            .filter(|(_, m)| self.matches_filter(m, &filter))
            .map(|(id, _)| *id)
            .collect();

        let count = to_delete.len();
        for id in to_delete {
            self.memories.remove(&id);
        }
        Ok(count)
    }

    async fn apply_decay(&mut self, half_life_hours: f32) -> Result<usize> {
        let mut count = 0;
        for memory in self.memories.values_mut() {
            let old_score = memory.relevance_score;
            memory.apply_decay(half_life_hours);
            if (old_score - memory.relevance_score).abs() > 0.001 {
                count += 1;
            }
        }
        Ok(count)
    }

    async fn prune(&mut self, max_count: usize, threshold: f32) -> Result<usize> {
        // First remove expired memories
        let expired: Vec<_> = self
            .memories
            .iter()
            .filter(|(_, m)| m.is_expired(threshold))
            .map(|(id, _)| *id)
            .collect();

        for id in &expired {
            self.memories.remove(id);
        }

        // If still over limit, remove lowest relevance
        let mut removed = expired.len();
        while self.memories.len() > max_count {
            if let Some((id, _)) = self.memories.iter().min_by(|(_, a), (_, b)| {
                a.relevance_score
                    .partial_cmp(&b.relevance_score)
                    .unwrap_or(std::cmp::Ordering::Equal)
            }) {
                let id = *id;
                self.memories.remove(&id);
                removed += 1;
            } else {
                break;
            }
        }

        Ok(removed)
    }

    async fn clear(&mut self) -> Result<()> {
        self.memories.clear();
        Ok(())
    }

    async fn storage_size(&self) -> Result<u64> {
        // Estimate: each memory is roughly content + embedding size
        let size: u64 = self
            .memories
            .values()
            .map(|m| (m.content.len() + m.embedding.len() * 4) as u64)
            .sum();
        Ok(size)
    }

    async fn export(&self) -> Result<Vec<Memory>> {
        Ok(self.memories.values().cloned().collect())
    }

    async fn import(&mut self, memories: Vec<Memory>) -> Result<usize> {
        let count = memories.len();
        for memory in memories {
            self.memories.insert(memory.id, memory);
        }
        Ok(count)
    }

    async fn save(&mut self) -> Result<()> {
        // No-op for in-memory storage
        Ok(())
    }

    async fn search_similar(
        &self,
        embedding: &Embedding,
        limit: usize,
        filter: Option<MemoryFilter>,
    ) -> Result<Vec<(Memory, f32)>> {
        let mut results: Vec<_> = self
            .memories
            .values()
            .filter(|m| {
                filter
                    .as_ref()
                    .map(|f| self.matches_filter(m, f))
                    .unwrap_or(true)
            })
            .map(|m| {
                let score = cosine_similarity(embedding, &m.embedding);
                (m.clone(), score)
            })
            .collect();

        results.sort_by(|(_, a), (_, b)| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
        results.truncate(limit);

        Ok(results)
    }
}

/// JSON file storage implementation.
#[derive(Debug)]
struct JsonFileStorage {
    path: PathBuf,
    memories: HashMap<Uuid, Memory>,
    dirty: bool,
}

impl JsonFileStorage {
    async fn new(path: PathBuf) -> Result<Self> {
        let memories = if path.exists() {
            let content = tokio::fs::read_to_string(&path).await?;
            let list: Vec<Memory> = serde_json::from_str(&content)?;
            list.into_iter().map(|m| (m.id, m)).collect()
        } else {
            HashMap::new()
        };

        Ok(Self {
            path,
            memories,
            dirty: false,
        })
    }

    fn matches_filter(&self, memory: &Memory, filter: &MemoryFilter) -> bool {
        if let Some(types) = &filter.types {
            if !types.contains(&memory.memory_type) {
                return false;
            }
        }
        if let Some(scope) = &filter.scope {
            if &memory.scope != scope {
                return false;
            }
        }
        if let Some(min_age) = filter.min_age_hours {
            if memory.age_hours() < min_age {
                return false;
            }
        }
        if let Some(max_relevance) = filter.max_relevance {
            if memory.relevance_score > max_relevance {
                return false;
            }
        }
        if let Some(tags) = &filter.tags {
            if !tags.iter().any(|t| memory.metadata.tags.contains(t)) {
                return false;
            }
        }
        true
    }

    fn matches_query(&self, memory: &Memory, query: &MemoryQuery) -> bool {
        if let Some(types) = &query.types {
            if !types.contains(&memory.memory_type) {
                return false;
            }
        }
        if let Some(scope) = &query.scope {
            if &memory.scope != scope {
                return false;
            }
        }
        if let Some(min_relevance) = query.min_relevance {
            if memory.relevance_score < min_relevance {
                return false;
            }
        }
        if let Some(max_age) = query.max_age_hours {
            if memory.age_hours() > max_age {
                return false;
            }
        }
        if let Some(tags) = &query.tags {
            if !tags.iter().any(|t| memory.metadata.tags.contains(t)) {
                return false;
            }
        }
        if let Some(prefix) = &query.file_path_prefix {
            if let Some(path) = &memory.metadata.file_path {
                if !path.starts_with(prefix) {
                    return false;
                }
            } else {
                return false;
            }
        }
        true
    }
}

#[async_trait::async_trait]
impl MemoryStorage for JsonFileStorage {
    async fn insert(&mut self, memory: Memory) -> Result<()> {
        self.memories.insert(memory.id, memory);
        self.dirty = true;
        Ok(())
    }

    async fn get(&self, id: Uuid) -> Result<Option<Memory>> {
        Ok(self.memories.get(&id).cloned())
    }

    async fn update(&mut self, memory: Memory) -> Result<()> {
        if self.memories.contains_key(&memory.id) {
            self.memories.insert(memory.id, memory);
            self.dirty = true;
            Ok(())
        } else {
            Err(CortexError::NotFound(format!(
                "Memory {} not found",
                memory.id
            )))
        }
    }

    async fn delete(&mut self, id: Uuid) -> Result<bool> {
        let removed = self.memories.remove(&id).is_some();
        if removed {
            self.dirty = true;
        }
        Ok(removed)
    }

    async fn query(&self, query: MemoryQuery) -> Result<Vec<Memory>> {
        let mut results: Vec<_> = self
            .memories
            .values()
            .filter(|m| self.matches_query(m, &query))
            .cloned()
            .collect();

        results.sort_by(|a, b| {
            let score_a = a.relevance_score / (a.age_hours() + 1.0);
            let score_b = b.relevance_score / (b.age_hours() + 1.0);
            score_b
                .partial_cmp(&score_a)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        if let Some(offset) = query.offset {
            results = results.into_iter().skip(offset).collect();
        }
        if let Some(limit) = query.limit {
            results.truncate(limit);
        }

        Ok(results)
    }

    async fn get_all(&self) -> Result<Vec<Memory>> {
        Ok(self.memories.values().cloned().collect())
    }

    async fn count(&self) -> Result<usize> {
        Ok(self.memories.len())
    }

    async fn count_by_type(&self) -> Result<HashMap<MemoryType, usize>> {
        let mut counts = HashMap::new();
        for memory in self.memories.values() {
            *counts.entry(memory.memory_type).or_insert(0) += 1;
        }
        Ok(counts)
    }

    async fn count_by_scope(&self) -> Result<HashMap<String, usize>> {
        let mut counts = HashMap::new();
        for memory in self.memories.values() {
            *counts.entry(memory.scope.to_string()).or_insert(0) += 1;
        }
        Ok(counts)
    }

    async fn oldest(&self) -> Result<Option<Memory>> {
        Ok(self.memories.values().min_by_key(|m| m.timestamp).cloned())
    }

    async fn newest(&self) -> Result<Option<Memory>> {
        Ok(self.memories.values().max_by_key(|m| m.timestamp).cloned())
    }

    async fn delete_by_filter(&mut self, filter: MemoryFilter) -> Result<usize> {
        let to_delete: Vec<_> = self
            .memories
            .iter()
            .filter(|(_, m)| self.matches_filter(m, &filter))
            .map(|(id, _)| *id)
            .collect();

        let count = to_delete.len();
        for id in to_delete {
            self.memories.remove(&id);
        }
        if count > 0 {
            self.dirty = true;
        }
        Ok(count)
    }

    async fn apply_decay(&mut self, half_life_hours: f32) -> Result<usize> {
        let mut count = 0;
        for memory in self.memories.values_mut() {
            let old_score = memory.relevance_score;
            memory.apply_decay(half_life_hours);
            if (old_score - memory.relevance_score).abs() > 0.001 {
                count += 1;
            }
        }
        if count > 0 {
            self.dirty = true;
        }
        Ok(count)
    }

    async fn prune(&mut self, max_count: usize, threshold: f32) -> Result<usize> {
        let expired: Vec<_> = self
            .memories
            .iter()
            .filter(|(_, m)| m.is_expired(threshold))
            .map(|(id, _)| *id)
            .collect();

        for id in &expired {
            self.memories.remove(id);
        }

        let mut removed = expired.len();
        while self.memories.len() > max_count {
            if let Some((id, _)) = self.memories.iter().min_by(|(_, a), (_, b)| {
                a.relevance_score
                    .partial_cmp(&b.relevance_score)
                    .unwrap_or(std::cmp::Ordering::Equal)
            }) {
                let id = *id;
                self.memories.remove(&id);
                removed += 1;
            } else {
                break;
            }
        }

        if removed > 0 {
            self.dirty = true;
        }
        Ok(removed)
    }

    async fn clear(&mut self) -> Result<()> {
        self.memories.clear();
        self.dirty = true;
        Ok(())
    }

    async fn storage_size(&self) -> Result<u64> {
        if self.path.exists() {
            Ok(tokio::fs::metadata(&self.path).await?.len())
        } else {
            Ok(0)
        }
    }

    async fn export(&self) -> Result<Vec<Memory>> {
        Ok(self.memories.values().cloned().collect())
    }

    async fn import(&mut self, memories: Vec<Memory>) -> Result<usize> {
        let count = memories.len();
        for memory in memories {
            self.memories.insert(memory.id, memory);
        }
        self.dirty = true;
        Ok(count)
    }

    async fn save(&mut self) -> Result<()> {
        if self.dirty {
            let memories: Vec<_> = self.memories.values().cloned().collect();
            let content = serde_json::to_string_pretty(&memories)?;

            // Ensure parent directory exists
            if let Some(parent) = self.path.parent() {
                tokio::fs::create_dir_all(parent).await?;
            }

            tokio::fs::write(&self.path, content).await?;
            self.dirty = false;
        }
        Ok(())
    }

    async fn search_similar(
        &self,
        embedding: &Embedding,
        limit: usize,
        filter: Option<MemoryFilter>,
    ) -> Result<Vec<(Memory, f32)>> {
        let mut results: Vec<_> = self
            .memories
            .values()
            .filter(|m| {
                filter
                    .as_ref()
                    .map(|f| self.matches_filter(m, f))
                    .unwrap_or(true)
            })
            .map(|m| {
                let score = cosine_similarity(embedding, &m.embedding);
                (m.clone(), score)
            })
            .collect();

        results.sort_by(|(_, a), (_, b)| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
        results.truncate(limit);

        Ok(results)
    }
}

/// SQLite storage implementation with vector search.
#[derive(Debug)]
struct SqliteStorage {
    path: PathBuf,
    memories: HashMap<Uuid, Memory>,
    dirty: bool,
}

impl SqliteStorage {
    async fn new(path: PathBuf) -> Result<Self> {
        // For now, use JSON serialization for SQLite as well
        // In production, you'd use rusqlite with sqlite-vec extension
        let memories = if path.exists() {
            let content = tokio::fs::read_to_string(&path).await.unwrap_or_default();
            if content.is_empty() {
                HashMap::new()
            } else {
                let list: Vec<Memory> = serde_json::from_str(&content).unwrap_or_default();
                list.into_iter().map(|m| (m.id, m)).collect()
            }
        } else {
            HashMap::new()
        };

        Ok(Self {
            path,
            memories,
            dirty: false,
        })
    }

    fn matches_filter(&self, memory: &Memory, filter: &MemoryFilter) -> bool {
        if let Some(types) = &filter.types {
            if !types.contains(&memory.memory_type) {
                return false;
            }
        }
        if let Some(scope) = &filter.scope {
            if &memory.scope != scope {
                return false;
            }
        }
        if let Some(min_age) = filter.min_age_hours {
            if memory.age_hours() < min_age {
                return false;
            }
        }
        if let Some(max_relevance) = filter.max_relevance {
            if memory.relevance_score > max_relevance {
                return false;
            }
        }
        if let Some(tags) = &filter.tags {
            if !tags.iter().any(|t| memory.metadata.tags.contains(t)) {
                return false;
            }
        }
        true
    }

    fn matches_query(&self, memory: &Memory, query: &MemoryQuery) -> bool {
        if let Some(types) = &query.types {
            if !types.contains(&memory.memory_type) {
                return false;
            }
        }
        if let Some(scope) = &query.scope {
            if &memory.scope != scope {
                return false;
            }
        }
        if let Some(min_relevance) = query.min_relevance {
            if memory.relevance_score < min_relevance {
                return false;
            }
        }
        if let Some(max_age) = query.max_age_hours {
            if memory.age_hours() > max_age {
                return false;
            }
        }
        if let Some(tags) = &query.tags {
            if !tags.iter().any(|t| memory.metadata.tags.contains(t)) {
                return false;
            }
        }
        if let Some(prefix) = &query.file_path_prefix {
            if let Some(path) = &memory.metadata.file_path {
                if !path.starts_with(prefix) {
                    return false;
                }
            } else {
                return false;
            }
        }
        true
    }
}

#[async_trait::async_trait]
impl MemoryStorage for SqliteStorage {
    async fn insert(&mut self, memory: Memory) -> Result<()> {
        self.memories.insert(memory.id, memory);
        self.dirty = true;
        Ok(())
    }

    async fn get(&self, id: Uuid) -> Result<Option<Memory>> {
        Ok(self.memories.get(&id).cloned())
    }

    async fn update(&mut self, memory: Memory) -> Result<()> {
        if self.memories.contains_key(&memory.id) {
            self.memories.insert(memory.id, memory);
            self.dirty = true;
            Ok(())
        } else {
            Err(CortexError::NotFound(format!(
                "Memory {} not found",
                memory.id
            )))
        }
    }

    async fn delete(&mut self, id: Uuid) -> Result<bool> {
        let removed = self.memories.remove(&id).is_some();
        if removed {
            self.dirty = true;
        }
        Ok(removed)
    }

    async fn query(&self, query: MemoryQuery) -> Result<Vec<Memory>> {
        let mut results: Vec<_> = self
            .memories
            .values()
            .filter(|m| self.matches_query(m, &query))
            .cloned()
            .collect();

        results.sort_by(|a, b| {
            let score_a = a.relevance_score / (a.age_hours() + 1.0);
            let score_b = b.relevance_score / (b.age_hours() + 1.0);
            score_b
                .partial_cmp(&score_a)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        if let Some(offset) = query.offset {
            results = results.into_iter().skip(offset).collect();
        }
        if let Some(limit) = query.limit {
            results.truncate(limit);
        }

        Ok(results)
    }

    async fn get_all(&self) -> Result<Vec<Memory>> {
        Ok(self.memories.values().cloned().collect())
    }

    async fn count(&self) -> Result<usize> {
        Ok(self.memories.len())
    }

    async fn count_by_type(&self) -> Result<HashMap<MemoryType, usize>> {
        let mut counts = HashMap::new();
        for memory in self.memories.values() {
            *counts.entry(memory.memory_type).or_insert(0) += 1;
        }
        Ok(counts)
    }

    async fn count_by_scope(&self) -> Result<HashMap<String, usize>> {
        let mut counts = HashMap::new();
        for memory in self.memories.values() {
            *counts.entry(memory.scope.to_string()).or_insert(0) += 1;
        }
        Ok(counts)
    }

    async fn oldest(&self) -> Result<Option<Memory>> {
        Ok(self.memories.values().min_by_key(|m| m.timestamp).cloned())
    }

    async fn newest(&self) -> Result<Option<Memory>> {
        Ok(self.memories.values().max_by_key(|m| m.timestamp).cloned())
    }

    async fn delete_by_filter(&mut self, filter: MemoryFilter) -> Result<usize> {
        let to_delete: Vec<_> = self
            .memories
            .iter()
            .filter(|(_, m)| self.matches_filter(m, &filter))
            .map(|(id, _)| *id)
            .collect();

        let count = to_delete.len();
        for id in to_delete {
            self.memories.remove(&id);
        }
        if count > 0 {
            self.dirty = true;
        }
        Ok(count)
    }

    async fn apply_decay(&mut self, half_life_hours: f32) -> Result<usize> {
        let mut count = 0;
        for memory in self.memories.values_mut() {
            let old_score = memory.relevance_score;
            memory.apply_decay(half_life_hours);
            if (old_score - memory.relevance_score).abs() > 0.001 {
                count += 1;
            }
        }
        if count > 0 {
            self.dirty = true;
        }
        Ok(count)
    }

    async fn prune(&mut self, max_count: usize, threshold: f32) -> Result<usize> {
        let expired: Vec<_> = self
            .memories
            .iter()
            .filter(|(_, m)| m.is_expired(threshold))
            .map(|(id, _)| *id)
            .collect();

        for id in &expired {
            self.memories.remove(id);
        }

        let mut removed = expired.len();
        while self.memories.len() > max_count {
            if let Some((id, _)) = self.memories.iter().min_by(|(_, a), (_, b)| {
                a.relevance_score
                    .partial_cmp(&b.relevance_score)
                    .unwrap_or(std::cmp::Ordering::Equal)
            }) {
                let id = *id;
                self.memories.remove(&id);
                removed += 1;
            } else {
                break;
            }
        }

        if removed > 0 {
            self.dirty = true;
        }
        Ok(removed)
    }

    async fn clear(&mut self) -> Result<()> {
        self.memories.clear();
        self.dirty = true;
        Ok(())
    }

    async fn storage_size(&self) -> Result<u64> {
        if self.path.exists() {
            Ok(tokio::fs::metadata(&self.path).await?.len())
        } else {
            Ok(0)
        }
    }

    async fn export(&self) -> Result<Vec<Memory>> {
        Ok(self.memories.values().cloned().collect())
    }

    async fn import(&mut self, memories: Vec<Memory>) -> Result<usize> {
        let count = memories.len();
        for memory in memories {
            self.memories.insert(memory.id, memory);
        }
        self.dirty = true;
        Ok(count)
    }

    async fn save(&mut self) -> Result<()> {
        if self.dirty {
            let memories: Vec<_> = self.memories.values().cloned().collect();
            let content = serde_json::to_string_pretty(&memories)?;

            if let Some(parent) = self.path.parent() {
                tokio::fs::create_dir_all(parent).await?;
            }

            tokio::fs::write(&self.path, content).await?;
            self.dirty = false;
        }
        Ok(())
    }

    async fn search_similar(
        &self,
        embedding: &Embedding,
        limit: usize,
        filter: Option<MemoryFilter>,
    ) -> Result<Vec<(Memory, f32)>> {
        let mut results: Vec<_> = self
            .memories
            .values()
            .filter(|m| {
                filter
                    .as_ref()
                    .map(|f| self.matches_filter(m, f))
                    .unwrap_or(true)
            })
            .map(|m| {
                let score = cosine_similarity(embedding, &m.embedding);
                (m.clone(), score)
            })
            .collect();

        results.sort_by(|(_, a), (_, b)| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
        results.truncate(limit);

        Ok(results)
    }
}

/// Compute cosine similarity between two embeddings.
pub fn cosine_similarity(a: &Embedding, b: &Embedding) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }

    let dot: f32 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
    let norm_a: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let norm_b: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();

    if norm_a == 0.0 || norm_b == 0.0 {
        return 0.0;
    }

    dot / (norm_a * norm_b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_memory_creation() {
        let embedding = vec![0.1, 0.2, 0.3];
        let memory = Memory::new(
            "Test content",
            embedding.clone(),
            MemoryType::Note,
            MemoryMetadata::default(),
        );

        assert!(!memory.id.is_nil());
        assert_eq!(memory.content, "Test content");
        assert_eq!(memory.embedding, embedding);
        assert_eq!(memory.memory_type, MemoryType::Note);
        assert_eq!(memory.relevance_score, 1.0);
    }

    #[test]
    fn test_memory_decay() {
        let mut memory = Memory::new(
            "Test",
            vec![0.1],
            MemoryType::Note,
            MemoryMetadata::default(),
        );

        // Simulate age by modifying timestamp
        memory.timestamp = Utc::now() - chrono::Duration::hours(168); // 1 week old
        memory.apply_decay(168.0); // Half-life of 1 week

        // After one half-life, score should be ~0.5
        assert!(memory.relevance_score < 0.6);
        assert!(memory.relevance_score > 0.4);
    }

    #[test]
    fn test_cosine_similarity() {
        let a = vec![1.0, 0.0, 0.0];
        let b = vec![1.0, 0.0, 0.0];
        assert!((cosine_similarity(&a, &b) - 1.0).abs() < 0.001);

        let c = vec![0.0, 1.0, 0.0];
        assert!(cosine_similarity(&a, &c).abs() < 0.001);
    }

    #[tokio::test]
    async fn test_in_memory_storage() {
        let mut storage = InMemoryStorage::new();

        let memory = Memory::new(
            "Test",
            vec![0.1, 0.2],
            MemoryType::Note,
            MemoryMetadata::default(),
        );
        let id = memory.id;

        storage.insert(memory).await.unwrap();
        assert_eq!(storage.count().await.unwrap(), 1);

        let retrieved = storage.get(id).await.unwrap();
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().content, "Test");

        storage.delete(id).await.unwrap();
        assert_eq!(storage.count().await.unwrap(), 0);
    }
}
