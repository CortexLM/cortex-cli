//! File System Module - High-Performance Parallel File Operations for Cortex Desktop
//!
//! This module provides Tauri commands for all file system operations with
//! optimizations including:
//! - Parallel directory reading with tokio JoinSet
//! - Thread-safe LRU caching with DashMap
//! - Rayon for CPU-bound sorting/filtering
//! - Semaphore-limited concurrency to prevent file handle exhaustion
//! - Shallow tree loading for lazy UI loading
//! - Background prefetching for cache warming
//! - Path traversal protection for all file operations

use dashmap::DashMap;
use futures::stream::{FuturesUnordered, StreamExt};
use lru::LruCache;
use notify::{Config, RecommendedWatcher, RecursiveMode, Watcher};
use parking_lot::Mutex;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::num::NonZeroUsize;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};
use tokio::fs;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use tracing::{error, info, warn};

// ============================================================================
// Path Traversal Protection
// ============================================================================

/// Allowed root directories for file operations.
/// These are typically the user's home directory and common workspace locations.
fn get_allowed_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();

    // User's home directory
    if let Some(home) = dirs::home_dir() {
        roots.push(home);
    }

    // Common development directories
    if let Some(docs) = dirs::document_dir() {
        roots.push(docs);
    }

    // Temp directory for temporary files
    roots.push(std::env::temp_dir());

    // On Windows, add common development paths and drives with user directories
    // Note: Development tools typically need broad file access for projects that can
    // be located anywhere. The sandbox here primarily protects against path traversal
    // attacks (../../../ patterns) rather than restricting which drives can be accessed.
    #[cfg(windows)]
    {
        // Add current working directory and its drive
        if let Ok(cwd) = std::env::current_dir() {
            roots.push(cwd);
        }

        // Add common Windows development paths
        let dev_paths = [
            "C:\\dev",
            "C:\\projects",
            "C:\\src",
            "C:\\Users",
            "D:\\dev",
            "D:\\projects",
        ];
        for p in dev_paths {
            let path = PathBuf::from(p);
            if path.exists() && !roots.contains(&path) {
                roots.push(path);
            }
        }

        // Add drive roots for drives that have user directories
        // This allows accessing projects on secondary drives
        for letter in b'C'..=b'Z' {
            let users_path = format!("{}:\\Users", letter as char);
            if PathBuf::from(&users_path).exists() {
                let drive = PathBuf::from(format!("{}:\\", letter as char));
                if !roots.contains(&drive) {
                    roots.push(drive);
                }
            }
        }
    }

    // On Unix, allow common development paths
    #[cfg(unix)]
    {
        let unix_paths = ["/home", "/Users", "/tmp", "/var/tmp"];
        for p in unix_paths {
            let path = PathBuf::from(p);
            if path.exists() {
                roots.push(path);
            }
        }
    }

    roots
}

/// Normalizes a path by resolving `.` and `..` components without filesystem access.
fn normalize_path_components(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();

    for component in path.components() {
        match component {
            Component::ParentDir => {
                // Only pop if we have something to pop and it's not a root
                if !normalized.pop() {
                    // If we can't pop, this is an attempt to go above root
                    // For relative paths, preserve the ..
                    if !path.is_absolute() {
                        normalized.push("..");
                    }
                }
            }
            Component::CurDir => {
                // Skip current directory markers
            }
            _ => {
                normalized.push(component);
            }
        }
    }

    normalized
}

/// Checks if a path contains path traversal sequences.
fn contains_path_traversal(path: &Path) -> bool {
    path.components().any(|c| matches!(c, Component::ParentDir))
}

/// Validates that a path is safe for file operations.
///
/// This function:
/// 1. Checks for path traversal sequences
/// 2. Normalizes the path
/// 3. Validates the path is within allowed roots
/// 4. Handles symlinks securely
fn validate_path_safe(path: &Path) -> Result<PathBuf, String> {
    // Normalize the path first
    let normalized = normalize_path_components(path);

    // If path exists, canonicalize it to resolve symlinks
    let canonical = if path.exists() {
        path.canonicalize()
            .map_err(|e| format!("Failed to canonicalize path: {}", e))?
    } else {
        // For non-existent paths, check if parent exists and canonicalize that
        if let Some(parent) = normalized.parent() {
            if parent.exists() {
                let canonical_parent = parent
                    .canonicalize()
                    .map_err(|e| format!("Failed to canonicalize parent: {}", e))?;
                let file_name = normalized
                    .file_name()
                    .ok_or_else(|| "Invalid file name".to_string())?;
                canonical_parent.join(file_name)
            } else {
                normalized.clone()
            }
        } else {
            normalized.clone()
        }
    };

    // Check against allowed roots
    let allowed_roots = get_allowed_roots();
    let is_within_allowed = allowed_roots.iter().any(|root| {
        if let Ok(canonical_root) = root.canonicalize() {
            canonical.starts_with(&canonical_root)
        } else {
            canonical.starts_with(root)
        }
    });

    if !is_within_allowed {
        return Err(format!(
            "Path '{}' is outside allowed directories",
            path.display()
        ));
    }

    // Additional symlink check for existing paths
    if path.exists() {
        if let Ok(metadata) = std::fs::symlink_metadata(path) {
            if metadata.file_type().is_symlink() {
                // Read the symlink target and validate it too
                if let Ok(target) = std::fs::read_link(path) {
                    let absolute_target = if target.is_absolute() {
                        target
                    } else {
                        path.parent().map(|p| p.join(&target)).unwrap_or(target)
                    };

                    let target_canonical = if absolute_target.exists() {
                        absolute_target
                            .canonicalize()
                            .map_err(|e| format!("Failed to canonicalize symlink target: {}", e))?
                    } else {
                        normalize_path_components(&absolute_target)
                    };

                    let target_is_safe = allowed_roots.iter().any(|root| {
                        if let Ok(canonical_root) = root.canonicalize() {
                            target_canonical.starts_with(&canonical_root)
                        } else {
                            target_canonical.starts_with(root)
                        }
                    });

                    if !target_is_safe {
                        return Err(format!(
                            "Symlink '{}' points outside allowed directories",
                            path.display()
                        ));
                    }
                }
            }
        }
    }

    Ok(canonical)
}

/// Validates a path for read operations (less restrictive).
fn validate_path_for_read(path: &Path) -> Result<PathBuf, String> {
    validate_path_safe(path)
}

/// Validates a path for write operations.
fn validate_path_for_write(path: &Path) -> Result<PathBuf, String> {
    // For write operations, check that we're not writing to system directories
    let normalized = normalize_path_components(path);

    // Forbid writing to obvious system paths
    let forbidden_prefixes: &[&str] = if cfg!(windows) {
        &[
            "C:\\Windows",
            "C:\\Program Files",
            "C:\\Program Files (x86)",
        ]
    } else {
        &[
            "/bin",
            "/sbin",
            "/usr/bin",
            "/usr/sbin",
            "/etc",
            "/var/log",
            "/boot",
        ]
    };

    let path_str = normalized.to_string_lossy().to_lowercase();
    for prefix in forbidden_prefixes {
        if path_str.starts_with(&prefix.to_lowercase()) {
            return Err(format!(
                "Writing to system directory '{}' is not allowed",
                path.display()
            ));
        }
    }

    validate_path_safe(path)
}

/// Validates a path for delete operations (most restrictive).
fn validate_path_for_delete(path: &Path) -> Result<PathBuf, String> {
    // Apply write validation first
    let validated = validate_path_for_write(path)?;

    // Additional checks for delete operations
    let normalized = normalize_path_components(path);

    // Prevent deletion of home directory itself
    if let Some(home) = dirs::home_dir() {
        if normalized == home || validated == home {
            return Err("Cannot delete home directory".to_string());
        }
    }

    // Prevent deletion of root directories
    if normalized.parent().is_none() || normalized.as_os_str().is_empty() {
        return Err("Cannot delete root directory".to_string());
    }

    Ok(validated)
}

/// Maximum concurrent file operations to prevent file handle exhaustion
const MAX_CONCURRENT_IO: usize = 100;

/// Maximum entries to process in a single batch
const BATCH_SIZE: usize = 50;

/// Cache TTL in seconds
const CACHE_TTL_SECS: u64 = 30;

/// Maximum cache entries
const MAX_CACHE_ENTRIES: usize = 500;

/// File system entry representing a file or directory
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileEntry {
    pub name: String,
    pub path: String,
    #[serde(rename = "isDir")]
    pub is_dir: bool,
    #[serde(rename = "isHidden")]
    pub is_hidden: bool,
    #[serde(rename = "isSymlink")]
    pub is_symlink: bool,
    pub size: Option<u64>,
    #[serde(rename = "modifiedAt")]
    pub modified_at: Option<u64>,
    pub extension: Option<String>,
    pub children: Option<Vec<FileEntry>>,
}

/// File metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileMetadata {
    pub path: String,
    #[serde(rename = "isDir")]
    pub is_dir: bool,
    #[serde(rename = "isFile")]
    pub is_file: bool,
    #[serde(rename = "isSymlink")]
    pub is_symlink: bool,
    #[serde(rename = "isHidden")]
    pub is_hidden: bool,
    pub size: u64,
    #[serde(rename = "modifiedAt")]
    pub modified_at: Option<u64>,
    #[serde(rename = "createdAt")]
    pub created_at: Option<u64>,
    #[serde(rename = "accessedAt")]
    pub accessed_at: Option<u64>,
    pub readonly: bool,
}

/// Event emitted when a watched file/directory changes
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileChangeEvent {
    #[serde(rename = "type")]
    pub event_type: String,
    pub paths: Vec<String>,
    #[serde(rename = "watchId")]
    pub watch_id: String,
}

/// Cached directory entry with timestamp
#[derive(Debug, Clone)]
struct CachedEntry {
    entries: Vec<FileEntry>,
    timestamp: Instant,
}

/// Thread-safe directory cache using DashMap for concurrent access
pub struct DirectoryCache {
    cache: DashMap<String, CachedEntry>,
    lru_order: Mutex<LruCache<String, ()>>,
    ttl: Duration,
}

impl DirectoryCache {
    pub fn new() -> Self {
        Self {
            cache: DashMap::new(),
            lru_order: Mutex::new(LruCache::new(NonZeroUsize::new(MAX_CACHE_ENTRIES).unwrap())),
            ttl: Duration::from_secs(CACHE_TTL_SECS),
        }
    }

    pub fn get(&self, path: &str) -> Option<Vec<FileEntry>> {
        if let Some(entry) = self.cache.get(path) {
            if entry.timestamp.elapsed() < self.ttl {
                self.lru_order.lock().get(path);
                return Some(entry.entries.clone());
            }
            drop(entry);
            self.cache.remove(path);
        }
        None
    }

    pub fn insert(&self, path: String, entries: Vec<FileEntry>) {
        let mut lru = self.lru_order.lock();

        if lru.len() >= MAX_CACHE_ENTRIES {
            if let Some((evicted_key, _)) = lru.pop_lru() {
                self.cache.remove(&evicted_key);
            }
        }

        lru.put(path.clone(), ());
        self.cache.insert(
            path,
            CachedEntry {
                entries,
                timestamp: Instant::now(),
            },
        );
    }

    pub fn invalidate(&self, path: &str) {
        self.cache.remove(path);
        self.lru_order.lock().pop(path);
    }

    pub fn invalidate_prefix(&self, prefix: &str) {
        let keys_to_remove: Vec<String> = self
            .cache
            .iter()
            .filter(|entry| entry.key().starts_with(prefix))
            .map(|entry| entry.key().clone())
            .collect();

        for key in keys_to_remove {
            self.cache.remove(&key);
            self.lru_order.lock().pop(&key);
        }
    }

    pub fn clear(&self) {
        self.cache.clear();
        self.lru_order.lock().clear();
    }
}

impl Default for DirectoryCache {
    fn default() -> Self {
        Self::new()
    }
}

/// State for managing file watchers with deduplication and debouncing
pub struct FileWatcherState {
    watchers: Mutex<HashMap<String, RecommendedWatcher>>,
    watched_paths: Mutex<HashMap<String, HashSet<String>>>,
    last_events: Mutex<HashMap<String, Instant>>,
    debounce_ms: u64,
}

impl FileWatcherState {
    pub fn new() -> Self {
        Self {
            watchers: Mutex::new(HashMap::new()),
            watched_paths: Mutex::new(HashMap::new()),
            last_events: Mutex::new(HashMap::new()),
            debounce_ms: 100,
        }
    }

    pub fn should_emit(&self, path: &str) -> bool {
        let mut last_events = self.last_events.lock();
        let now = Instant::now();

        if let Some(last) = last_events.get(path) {
            if now.duration_since(*last) < Duration::from_millis(self.debounce_ms) {
                return false;
            }
        }

        last_events.insert(path.to_string(), now);
        true
    }

    pub fn is_path_watched(&self, path: &str) -> bool {
        let watched = self.watched_paths.lock();
        watched.get(path).map(|s| !s.is_empty()).unwrap_or(false)
    }

    pub fn register_watch(&self, path: &str, watch_id: &str) {
        let mut watched = self.watched_paths.lock();
        watched
            .entry(path.to_string())
            .or_default()
            .insert(watch_id.to_string());
    }

    pub fn unregister_watch(&self, path: &str, watch_id: &str) {
        let mut watched = self.watched_paths.lock();
        if let Some(ids) = watched.get_mut(path) {
            ids.remove(watch_id);
            if ids.is_empty() {
                watched.remove(path);
            }
        }
    }

    pub fn get_watch_ids(&self, path: &str) -> Vec<String> {
        let watched = self.watched_paths.lock();
        watched
            .get(path)
            .map(|s| s.iter().cloned().collect())
            .unwrap_or_default()
    }

    pub fn cleanup_debounce(&self) {
        let mut last_events = self.last_events.lock();
        let now = Instant::now();
        let threshold = Duration::from_secs(60);
        last_events.retain(|_, time| now.duration_since(*time) < threshold);
    }
}

impl Default for FileWatcherState {
    fn default() -> Self {
        Self::new()
    }
}

/// Global IO semaphore for limiting concurrent file operations
pub struct IoSemaphore {
    semaphore: Arc<Semaphore>,
}

impl IoSemaphore {
    pub fn new() -> Self {
        Self {
            semaphore: Arc::new(Semaphore::new(MAX_CONCURRENT_IO)),
        }
    }

    pub fn get(&self) -> Arc<Semaphore> {
        Arc::clone(&self.semaphore)
    }
}

impl Default for IoSemaphore {
    fn default() -> Self {
        Self::new()
    }
}

fn is_hidden(name: &str, _path: &Path) -> bool {
    if name.starts_with('.') {
        return true;
    }

    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if let Ok(metadata) = std::fs::metadata(_path) {
            const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
            return (metadata.file_attributes() & FILE_ATTRIBUTE_HIDDEN) != 0;
        }
    }

    false
}

fn should_ignore(name: &str) -> bool {
    matches!(
        name,
        "node_modules"
            | "target"
            | "dist"
            | "build"
            | ".git"
            | ".svn"
            | ".hg"
            | "__pycache__"
            | ".pytest_cache"
            | ".mypy_cache"
            | ".tox"
            | ".eggs"
            | "*.egg-info"
            | ".venv"
            | "venv"
            | ".env"
            | "env"
            | ".next"
            | ".nuxt"
            | ".cache"
            | ".parcel-cache"
            | "coverage"
            | ".nyc_output"
    )
}

fn get_extension(name: &str) -> Option<String> {
    Path::new(name)
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|s| s.to_lowercase())
}

fn system_time_to_unix(time: SystemTime) -> Option<u64> {
    time.duration_since(UNIX_EPOCH).ok().map(|d| d.as_secs())
}

/// Parallel sort using rayon
fn parallel_sort_entries(entries: &mut [FileEntry]) {
    entries.par_sort_by(|a, b| match (a.is_dir, b.is_dir) {
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
    });
}

/// Fetch metadata for a single path - used in parallel batch operations
async fn fetch_entry_metadata(
    path: PathBuf,
    semaphore: Arc<Semaphore>,
) -> Option<(PathBuf, std::fs::Metadata, bool)> {
    let _permit = semaphore.acquire().await.ok()?;

    let path_clone = path.clone();
    let result = tokio::task::spawn_blocking(move || {
        let metadata = std::fs::metadata(&path_clone).ok()?;
        let is_symlink = std::fs::symlink_metadata(&path_clone)
            .map(|m| m.file_type().is_symlink())
            .unwrap_or(false);
        Some((path_clone, metadata, is_symlink))
    })
    .await
    .ok()?;

    result
}

/// Read directory entries in parallel batches
async fn read_directory_parallel(
    dir_path: PathBuf,
    show_hidden: bool,
    include_ignored: bool,
    semaphore: Arc<Semaphore>,
) -> Result<Vec<FileEntry>, String> {
    let _permit = semaphore
        .clone()
        .acquire_owned()
        .await
        .map_err(|e| format!("Semaphore error: {}", e))?;

    let raw_entries: Vec<PathBuf> = tokio::task::spawn_blocking(move || {
        let mut paths = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&dir_path) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                let entry_path = entry.path();

                let hidden = is_hidden(&name, &entry_path);
                let ignored = should_ignore(&name);

                if hidden && !show_hidden {
                    continue;
                }
                if ignored && !include_ignored {
                    continue;
                }

                paths.push(entry_path);
            }
        }
        paths
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?;

    drop(_permit);

    let mut entries = Vec::with_capacity(raw_entries.len());

    for chunk in raw_entries.chunks(BATCH_SIZE) {
        let mut futures = FuturesUnordered::new();

        for path in chunk {
            let path = path.clone();
            let sem = Arc::clone(&semaphore);
            futures.push(fetch_entry_metadata(path, sem));
        }

        while let Some(result) = futures.next().await {
            if let Some((path, metadata, is_symlink)) = result {
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();

                let is_dir = metadata.is_dir();
                let modified_at = metadata.modified().ok().and_then(system_time_to_unix);

                entries.push(FileEntry {
                    name: name.clone(),
                    path: path.to_string_lossy().to_string(),
                    is_dir,
                    is_hidden: is_hidden(&name, &path),
                    is_symlink,
                    size: if is_dir { None } else { Some(metadata.len()) },
                    modified_at,
                    extension: if is_dir { None } else { get_extension(&name) },
                    children: None,
                });
            }
        }
    }

    parallel_sort_entries(&mut entries);
    Ok(entries)
}

/// Build file tree with parallel recursive traversal using JoinSet
fn build_file_tree_parallel(
    path: PathBuf,
    depth: u32,
    show_hidden: bool,
    include_ignored: bool,
    semaphore: Arc<Semaphore>,
    cache: Arc<DirectoryCache>,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<FileEntry, String>> + Send>> {
    Box::pin(async move {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| path.to_string_lossy().to_string());

        let path_clone = path.clone();
        let (metadata, is_symlink) = tokio::task::spawn_blocking(move || {
            let metadata = std::fs::metadata(&path_clone)?;
            let is_symlink = std::fs::symlink_metadata(&path_clone)
                .map(|m| m.file_type().is_symlink())
                .unwrap_or(false);
            Ok::<_, std::io::Error>((metadata, is_symlink))
        })
        .await
        .map_err(|e| format!("Task join error: {}", e))?
        .map_err(|e| format!("Failed to get metadata: {}", e))?;

        let is_dir = metadata.is_dir();
        let modified_at = metadata.modified().ok().and_then(system_time_to_unix);

        let mut entry = FileEntry {
            name: name.clone(),
            path: path.to_string_lossy().to_string(),
            is_dir,
            is_hidden: is_hidden(&name, &path),
            is_symlink,
            size: if is_dir { None } else { Some(metadata.len()) },
            modified_at,
            extension: if is_dir { None } else { get_extension(&name) },
            children: None,
        };

        if is_dir && depth > 0 {
            let cache_key = path.to_string_lossy().to_string();

            let immediate_children = if let Some(cached) = cache.get(&cache_key) {
                cached
            } else {
                let children = read_directory_parallel(
                    path.clone(),
                    show_hidden,
                    include_ignored,
                    Arc::clone(&semaphore),
                )
                .await?;
                cache.insert(cache_key.clone(), children.clone());
                children
            };

            if depth == 1 {
                entry.children = Some(immediate_children);
            } else {
                let mut join_set: JoinSet<Result<FileEntry, String>> = JoinSet::new();

                for child in immediate_children {
                    if child.is_dir {
                        let child_path = PathBuf::from(&child.path);
                        let sem = Arc::clone(&semaphore);
                        let cache_clone = Arc::clone(&cache);

                        join_set.spawn(build_file_tree_parallel(
                            child_path,
                            depth - 1,
                            show_hidden,
                            include_ignored,
                            sem,
                            cache_clone,
                        ));
                    } else {
                        let child_owned = child;
                        join_set.spawn(async move { Ok(child_owned) });
                    }
                }

                let mut children = Vec::new();
                while let Some(result) = join_set.join_next().await {
                    match result {
                        Ok(Ok(child_entry)) => children.push(child_entry),
                        Ok(Err(e)) => warn!("Failed to read child: {}", e),
                        Err(e) => warn!("Task join error: {}", e),
                    }
                }

                parallel_sort_entries(&mut children);
                entry.children = Some(children);
            }
        }

        Ok(entry)
    })
}

#[tauri::command]
pub async fn fs_read_file(path: String) -> Result<String, String> {
    let file_path = PathBuf::from(&path);

    // Validate path to prevent traversal attacks
    let validated_path = validate_path_for_read(&file_path)?;

    if !validated_path.exists() {
        return Err(format!("File does not exist: {}", path));
    }

    if !validated_path.is_file() {
        return Err(format!("Path is not a file: {}", path));
    }

    // Try reading as UTF-8 first, fall back to lossy conversion for non-UTF-8 files
    match fs::read_to_string(&validated_path).await {
        Ok(content) => Ok(content),
        Err(e) if e.kind() == std::io::ErrorKind::InvalidData => {
            // File is not valid UTF-8, try lossy conversion
            let bytes = fs::read(&validated_path)
                .await
                .map_err(|e| format!("Failed to read file: {}", e))?;
            Ok(String::from_utf8_lossy(&bytes).into_owned())
        }
        Err(e) => Err(format!("Failed to read file: {}", e)),
    }
}

#[tauri::command]
pub async fn fs_read_file_binary(path: String) -> Result<String, String> {
    let file_path = PathBuf::from(&path);

    // Validate path to prevent traversal attacks
    let validated_path = validate_path_for_read(&file_path)?;

    if !validated_path.exists() {
        return Err(format!("File does not exist: {}", path));
    }

    let bytes = fs::read(&validated_path)
        .await
        .map_err(|e| format!("Failed to read file: {}", e))?;

    use base64::{Engine, engine::general_purpose::STANDARD};
    Ok(STANDARD.encode(bytes))
}

#[tauri::command]
pub async fn fs_write_file(app: AppHandle, path: String, content: String) -> Result<(), String> {
    let file_path = PathBuf::from(&path);

    // Validate path to prevent traversal attacks
    let validated_path = validate_path_for_write(&file_path)?;

    if let Some(parent) = validated_path.parent() {
        if !parent.exists() {
            fs::create_dir_all(parent)
                .await
                .map_err(|e| format!("Failed to create directory: {}", e))?;
        }

        let cache = app.state::<Arc<DirectoryCache>>();
        cache.invalidate(&parent.to_string_lossy());
    }

    fs::write(&validated_path, content)
        .await
        .map_err(|e| format!("Failed to write file: {}", e))?;

    info!("Wrote file: {}", path);
    Ok(())
}

#[tauri::command]
pub async fn fs_write_file_binary(
    app: AppHandle,
    path: String,
    content: String,
) -> Result<(), String> {
    use base64::{Engine, engine::general_purpose::STANDARD};

    let bytes = STANDARD
        .decode(&content)
        .map_err(|e| format!("Invalid base64 content: {}", e))?;

    let file_path = PathBuf::from(&path);

    // Validate path to prevent traversal attacks
    let validated_path = validate_path_for_write(&file_path)?;

    if let Some(parent) = validated_path.parent() {
        if !parent.exists() {
            fs::create_dir_all(parent)
                .await
                .map_err(|e| format!("Failed to create directory: {}", e))?;
        }

        let cache = app.state::<Arc<DirectoryCache>>();
        cache.invalidate(&parent.to_string_lossy());
    }

    fs::write(&validated_path, bytes)
        .await
        .map_err(|e| format!("Failed to write file: {}", e))?;

    info!("Wrote binary file: {}", path);
    Ok(())
}

#[tauri::command]
pub async fn fs_delete_file(app: AppHandle, path: String) -> Result<(), String> {
    let file_path = PathBuf::from(&path);

    // Validate path to prevent traversal attacks
    let validated_path = validate_path_for_delete(&file_path)?;

    if !validated_path.exists() {
        return Ok(());
    }

    if !validated_path.is_file() {
        return Err(format!("Path is not a file: {}", path));
    }

    if let Some(parent) = validated_path.parent() {
        let cache = app.state::<Arc<DirectoryCache>>();
        cache.invalidate(&parent.to_string_lossy());
    }

    fs::remove_file(&validated_path)
        .await
        .map_err(|e| format!("Failed to delete file: {}", e))?;

    info!("Deleted file: {}", path);
    Ok(())
}

#[tauri::command]
pub async fn fs_create_file(app: AppHandle, path: String) -> Result<(), String> {
    let file_path = PathBuf::from(&path);

    // Validate path to prevent traversal attacks
    let validated_path = validate_path_for_write(&file_path)?;

    if validated_path.exists() {
        return Err(format!("File already exists: {}", path));
    }

    if let Some(parent) = validated_path.parent() {
        if !parent.exists() {
            fs::create_dir_all(parent)
                .await
                .map_err(|e| format!("Failed to create directory: {}", e))?;
        }

        let cache = app.state::<Arc<DirectoryCache>>();
        cache.invalidate(&parent.to_string_lossy());
    }

    fs::write(&validated_path, "")
        .await
        .map_err(|e| format!("Failed to create file: {}", e))?;

    info!("Created file: {}", path);
    Ok(())
}

#[tauri::command]
pub async fn fs_create_directory(app: AppHandle, path: String) -> Result<(), String> {
    let dir_path = PathBuf::from(&path);

    // Validate path to prevent traversal attacks
    let validated_path = validate_path_for_write(&dir_path)?;

    if validated_path.exists() {
        return Err(format!("Directory already exists: {}", path));
    }

    if let Some(parent) = validated_path.parent() {
        let cache = app.state::<Arc<DirectoryCache>>();
        cache.invalidate(&parent.to_string_lossy());
    }

    fs::create_dir_all(&validated_path)
        .await
        .map_err(|e| format!("Failed to create directory: {}", e))?;

    info!("Created directory: {}", path);
    Ok(())
}

#[tauri::command]
pub async fn fs_delete_directory(
    app: AppHandle,
    path: String,
    recursive: bool,
) -> Result<(), String> {
    let dir_path = PathBuf::from(&path);

    // Validate path to prevent traversal attacks
    let validated_path = validate_path_for_delete(&dir_path)?;

    if !validated_path.exists() {
        return Ok(());
    }

    if !validated_path.is_dir() {
        return Err(format!("Path is not a directory: {}", path));
    }

    let cache = app.state::<Arc<DirectoryCache>>();
    cache.invalidate_prefix(&path);

    if let Some(parent) = validated_path.parent() {
        cache.invalidate(&parent.to_string_lossy());
    }

    if recursive {
        fs::remove_dir_all(&validated_path)
            .await
            .map_err(|e| format!("Failed to delete directory: {}", e))?;
    } else {
        fs::remove_dir(&validated_path)
            .await
            .map_err(|e| format!("Failed to delete directory (not empty?): {}", e))?;
    }

    info!("Deleted directory: {}", path);
    Ok(())
}

#[tauri::command]
pub async fn fs_rename(app: AppHandle, old_path: String, new_path: String) -> Result<(), String> {
    let from = PathBuf::from(&old_path);
    let to = PathBuf::from(&new_path);

    // Validate paths to prevent traversal attacks
    let validated_from = validate_path_for_write(&from)?;
    let validated_to = validate_path_for_write(&to)?;

    if !validated_from.exists() {
        return Err(format!("Source does not exist: {}", old_path));
    }

    if validated_to.exists() {
        return Err(format!("Destination already exists: {}", new_path));
    }

    if let Some(parent) = validated_to.parent() {
        if !parent.exists() {
            fs::create_dir_all(parent)
                .await
                .map_err(|e| format!("Failed to create parent directory: {}", e))?;
        }
    }

    let cache = app.state::<Arc<DirectoryCache>>();
    if let Some(parent) = validated_from.parent() {
        cache.invalidate(&parent.to_string_lossy());
    }
    if let Some(parent) = validated_to.parent() {
        cache.invalidate(&parent.to_string_lossy());
    }
    cache.invalidate_prefix(&old_path);

    fs::rename(&validated_from, &validated_to)
        .await
        .map_err(|e| format!("Failed to rename: {}", e))?;

    info!("Renamed {} to {}", old_path, new_path);
    Ok(())
}

#[tauri::command]
pub async fn fs_copy_file(
    app: AppHandle,
    source: String,
    destination: String,
) -> Result<(), String> {
    let from = PathBuf::from(&source);
    let to = PathBuf::from(&destination);

    // Validate paths to prevent traversal attacks
    let validated_from = validate_path_for_read(&from)?;
    let validated_to = validate_path_for_write(&to)?;

    if !validated_from.exists() {
        return Err(format!("Source file does not exist: {}", source));
    }

    if !validated_from.is_file() {
        return Err(format!("Source is not a file: {}", source));
    }

    if let Some(parent) = validated_to.parent() {
        if !parent.exists() {
            fs::create_dir_all(parent)
                .await
                .map_err(|e| format!("Failed to create parent directory: {}", e))?;
        }

        let cache = app.state::<Arc<DirectoryCache>>();
        cache.invalidate(&parent.to_string_lossy());
    }

    fs::copy(&validated_from, &validated_to)
        .await
        .map_err(|e| format!("Failed to copy file: {}", e))?;

    info!("Copied {} to {}", source, destination);
    Ok(())
}

#[tauri::command]
pub async fn fs_move(app: AppHandle, source: String, destination: String) -> Result<(), String> {
    let from = PathBuf::from(&source);
    let to = PathBuf::from(&destination);

    // Validate paths to prevent traversal attacks
    let validated_from = validate_path_for_delete(&from)?;
    let validated_to = validate_path_for_write(&to)?;

    if !validated_from.exists() {
        return Err(format!("Source does not exist: {}", source));
    }

    if validated_to.exists() {
        return Err(format!("Destination already exists: {}", destination));
    }

    if let Some(parent) = validated_to.parent() {
        if !parent.exists() {
            fs::create_dir_all(parent)
                .await
                .map_err(|e| format!("Failed to create parent directory: {}", e))?;
        }
    }

    let cache = app.state::<Arc<DirectoryCache>>();
    if let Some(parent) = validated_from.parent() {
        cache.invalidate(&parent.to_string_lossy());
    }
    if let Some(parent) = validated_to.parent() {
        cache.invalidate(&parent.to_string_lossy());
    }
    cache.invalidate_prefix(&source);

    match fs::rename(&validated_from, &validated_to).await {
        Ok(_) => {}
        Err(_) => {
            if validated_from.is_file() {
                fs::copy(&validated_from, &validated_to)
                    .await
                    .map_err(|e| format!("Failed to copy file: {}", e))?;
                fs::remove_file(&validated_from)
                    .await
                    .map_err(|e| format!("Failed to remove source: {}", e))?;
            } else {
                copy_dir_recursive(&validated_from, &validated_to).await?;
                fs::remove_dir_all(&validated_from)
                    .await
                    .map_err(|e| format!("Failed to remove source directory: {}", e))?;
            }
        }
    }

    info!("Moved {} to {}", source, destination);
    Ok(())
}

async fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst)
        .await
        .map_err(|e| format!("Failed to create directory: {}", e))?;

    let mut entries = fs::read_dir(src)
        .await
        .map_err(|e| format!("Failed to read directory: {}", e))?;

    while let Some(entry) = entries
        .next_entry()
        .await
        .map_err(|e| format!("Failed to read entry: {}", e))?
    {
        let entry_path = entry.path();
        let dest_path = dst.join(entry.file_name());

        if entry_path.is_dir() {
            Box::pin(copy_dir_recursive(&entry_path, &dest_path)).await?;
        } else {
            fs::copy(&entry_path, &dest_path)
                .await
                .map_err(|e| format!("Failed to copy file: {}", e))?;
        }
    }

    Ok(())
}

#[tauri::command]
pub async fn fs_list_directory(
    app: AppHandle,
    path: String,
    show_hidden: bool,
    include_ignored: bool,
) -> Result<Vec<FileEntry>, String> {
    let dir_path = PathBuf::from(&path);

    if !dir_path.exists() {
        return Err(format!("Directory does not exist: {}", path));
    }

    if !dir_path.is_dir() {
        return Err(format!("Path is not a directory: {}", path));
    }

    let cache = app.state::<Arc<DirectoryCache>>();
    let cache_key = format!("{}:{}:{}", path, show_hidden, include_ignored);

    if let Some(cached) = cache.get(&cache_key) {
        return Ok(cached);
    }

    let semaphore = app.state::<Arc<IoSemaphore>>();
    let entries =
        read_directory_parallel(dir_path, show_hidden, include_ignored, semaphore.get()).await?;

    cache.insert(cache_key, entries.clone());
    Ok(entries)
}

#[tauri::command]
pub async fn fs_get_file_tree(
    app: AppHandle,
    path: String,
    depth: u32,
    show_hidden: bool,
    include_ignored: bool,
) -> Result<FileEntry, String> {
    let dir_path = PathBuf::from(&path);

    if !dir_path.exists() {
        return Err(format!("Path does not exist: {}", path));
    }

    let semaphore = app.state::<Arc<IoSemaphore>>();
    let cache = app.state::<Arc<DirectoryCache>>();

    build_file_tree_parallel(
        dir_path,
        depth,
        show_hidden,
        include_ignored,
        semaphore.get(),
        Arc::clone(cache.inner()),
    )
    .await
}

/// Get a shallow file tree (immediate children only) for lazy loading UI
#[tauri::command]
pub async fn fs_get_file_tree_shallow(
    app: AppHandle,
    path: String,
    show_hidden: bool,
    include_ignored: bool,
) -> Result<FileEntry, String> {
    let dir_path = PathBuf::from(&path);

    if !dir_path.exists() {
        return Err(format!("Path does not exist: {}", path));
    }

    let name = dir_path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| dir_path.to_string_lossy().to_string());

    let path_clone = dir_path.clone();
    let (metadata, is_symlink) = tokio::task::spawn_blocking(move || {
        let metadata = std::fs::metadata(&path_clone)?;
        let is_symlink = std::fs::symlink_metadata(&path_clone)
            .map(|m| m.file_type().is_symlink())
            .unwrap_or(false);
        Ok::<_, std::io::Error>((metadata, is_symlink))
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
    .map_err(|e| format!("Failed to get metadata: {}", e))?;

    let is_dir = metadata.is_dir();
    let modified_at = metadata.modified().ok().and_then(system_time_to_unix);

    let mut entry = FileEntry {
        name: name.clone(),
        path: path.clone(),
        is_dir,
        is_hidden: is_hidden(&name, &dir_path),
        is_symlink,
        size: if is_dir { None } else { Some(metadata.len()) },
        modified_at,
        extension: if is_dir { None } else { get_extension(&name) },
        children: None,
    };

    if is_dir {
        let cache = app.state::<Arc<DirectoryCache>>();
        let cache_key = format!("{}:{}:{}", path, show_hidden, include_ignored);

        let children = if let Some(cached) = cache.get(&cache_key) {
            cached
        } else {
            let semaphore = app.state::<Arc<IoSemaphore>>();
            let entries =
                read_directory_parallel(dir_path, show_hidden, include_ignored, semaphore.get())
                    .await?;
            cache.insert(cache_key, entries.clone());
            entries
        };

        let shallow_children: Vec<FileEntry> = children
            .into_iter()
            .map(|mut child| {
                child.children = if child.is_dir { Some(Vec::new()) } else { None };
                child
            })
            .collect();

        entry.children = Some(shallow_children);
    }

    Ok(entry)
}

/// Prefetch directories in background to warm the cache
#[tauri::command]
pub async fn fs_prefetch_directory(
    app: AppHandle,
    paths: Vec<String>,
    show_hidden: bool,
    include_ignored: bool,
) -> Result<(), String> {
    let semaphore = app.state::<Arc<IoSemaphore>>();
    let cache = app.state::<Arc<DirectoryCache>>();

    let mut join_set: JoinSet<()> = JoinSet::new();

    for path in paths {
        let dir_path = PathBuf::from(&path);
        if !dir_path.exists() || !dir_path.is_dir() {
            continue;
        }

        let cache_key = format!("{}:{}:{}", path, show_hidden, include_ignored);

        if cache.get(&cache_key).is_some() {
            continue;
        }

        let sem = semaphore.get();
        let cache_clone = Arc::clone(cache.inner());

        join_set.spawn(async move {
            match read_directory_parallel(dir_path.clone(), show_hidden, include_ignored, sem).await
            {
                Ok(entries) => {
                    cache_clone.insert(cache_key, entries);
                }
                Err(e) => {
                    warn!("Failed to prefetch {}: {}", dir_path.display(), e);
                }
            }
        });
    }

    while join_set.join_next().await.is_some() {}

    Ok(())
}

/// Clear the directory cache
#[tauri::command]
pub async fn fs_clear_cache(app: AppHandle) -> Result<(), String> {
    let cache = app.state::<Arc<DirectoryCache>>();
    cache.clear();
    info!("Directory cache cleared");
    Ok(())
}

#[tauri::command]
pub async fn fs_get_metadata(path: String) -> Result<FileMetadata, String> {
    let file_path = PathBuf::from(&path);

    if !file_path.exists() {
        return Err(format!("Path does not exist: {}", path));
    }

    let path_clone = file_path.clone();
    let (metadata, symlink_metadata) = tokio::task::spawn_blocking(move || {
        let metadata = std::fs::metadata(&path_clone)?;
        let symlink_metadata = std::fs::symlink_metadata(&path_clone)?;
        Ok::<_, std::io::Error>((metadata, symlink_metadata))
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
    .map_err(|e| format!("Failed to get metadata: {}", e))?;

    let name = file_path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();

    Ok(FileMetadata {
        path,
        is_dir: metadata.is_dir(),
        is_file: metadata.is_file(),
        is_symlink: symlink_metadata.file_type().is_symlink(),
        is_hidden: is_hidden(&name, &file_path),
        size: metadata.len(),
        modified_at: metadata.modified().ok().and_then(system_time_to_unix),
        created_at: metadata.created().ok().and_then(system_time_to_unix),
        accessed_at: metadata.accessed().ok().and_then(system_time_to_unix),
        readonly: metadata.permissions().readonly(),
    })
}

#[tauri::command]
pub async fn fs_exists(path: String) -> Result<bool, String> {
    Ok(PathBuf::from(&path).exists())
}

#[tauri::command]
pub async fn fs_is_file(path: String) -> Result<bool, String> {
    Ok(PathBuf::from(&path).is_file())
}

#[tauri::command]
pub async fn fs_is_directory(path: String) -> Result<bool, String> {
    Ok(PathBuf::from(&path).is_dir())
}

/// Check if a path matches any of the exclude patterns
fn matches_exclude_pattern(path: &Path, exclude_patterns: &[String]) -> bool {
    let path_str = path.to_string_lossy();

    for pattern in exclude_patterns {
        // Try to match the pattern against the path
        if let Ok(glob_pattern) = glob::Pattern::new(pattern) {
            // Check if the pattern matches the full path or any component
            if glob_pattern.matches(&path_str) {
                return true;
            }

            // Also try matching against just the path components
            // This handles patterns like "**/node_modules/**"
            let normalized_pattern = pattern
                .replace("\\", "/")
                .trim_start_matches("**/")
                .to_string();

            if let Ok(simple_pattern) = glob::Pattern::new(&normalized_pattern) {
                // Check if any part of the path matches
                for component in path.components() {
                    if let std::path::Component::Normal(name) = component {
                        if simple_pattern.matches(&name.to_string_lossy()) {
                            return true;
                        }
                    }
                }
            }

            // Check if the path string contains the pattern's key parts
            // This handles glob patterns that should match directory trees
            let key_part = pattern
                .replace("**/", "")
                .replace("/**", "")
                .replace("*", "");

            if !key_part.is_empty() && path_str.contains(&key_part) {
                return true;
            }
        }
    }

    false
}

#[tauri::command]
pub async fn fs_watch_directory(
    app: AppHandle,
    path: String,
    watch_id: String,
    exclude_patterns: Option<Vec<String>>,
) -> Result<(), String> {
    let watcher_state = app.state::<Arc<FileWatcherState>>();
    let dir_path = PathBuf::from(&path);

    if !dir_path.exists() {
        return Err(format!("Directory does not exist: {}", path));
    }

    let normalized_path = dir_path
        .canonicalize()
        .unwrap_or(dir_path.clone())
        .to_string_lossy()
        .to_string();

    {
        let watchers = watcher_state.watchers.lock();
        if watchers.contains_key(&watch_id) {
            return Ok(());
        }
    }

    watcher_state.register_watch(&normalized_path, &watch_id);

    // Get exclude patterns, defaulting to empty if not provided
    let exclude = exclude_patterns.unwrap_or_default();

    let already_has_watcher = {
        let watchers = watcher_state.watchers.lock();
        watchers.keys().any(|existing_id| existing_id != &watch_id)
            && watcher_state.get_watch_ids(&normalized_path).len() > 1
    };

    if !already_has_watcher || watcher_state.get_watch_ids(&normalized_path).len() == 1 {
        let app_clone = app.clone();
        let watcher_state_clone = Arc::clone(&watcher_state);
        let normalized_path_clone = normalized_path.clone();
        let cache = app.state::<Arc<DirectoryCache>>();
        let cache_clone = Arc::clone(cache.inner());
        let exclude_clone = exclude.clone();

        let mut watcher = RecommendedWatcher::new(
            move |result: Result<notify::Event, notify::Error>| match result {
                Ok(event) => {
                    if matches!(event.kind, notify::EventKind::Access(_)) {
                        return;
                    }

                    // Check if any event path matches exclude patterns
                    let should_exclude = event
                        .paths
                        .iter()
                        .any(|p| matches_exclude_pattern(p, &exclude_clone));

                    if should_exclude {
                        return;
                    }

                    let event_type = match event.kind {
                        notify::EventKind::Create(_) => "create",
                        notify::EventKind::Modify(_) => "modify",
                        notify::EventKind::Remove(_) => "remove",
                        notify::EventKind::Any => "any",
                        notify::EventKind::Other => "other",
                        _ => return,
                    };

                    let first_path = event
                        .paths
                        .first()
                        .map(|p| p.to_string_lossy().to_string())
                        .unwrap_or_default();

                    if !watcher_state_clone.should_emit(&first_path) {
                        return;
                    }

                    for event_path in &event.paths {
                        if let Some(parent) = event_path.parent() {
                            cache_clone.invalidate(&parent.to_string_lossy());
                        }
                    }

                    let paths: Vec<String> = event
                        .paths
                        .iter()
                        .map(|p| p.to_string_lossy().to_string())
                        .collect();

                    let watch_ids = watcher_state_clone.get_watch_ids(&normalized_path_clone);

                    for wid in watch_ids {
                        let change_event = FileChangeEvent {
                            event_type: event_type.to_string(),
                            paths: paths.clone(),
                            watch_id: wid,
                        };

                        if let Err(e) = app_clone.emit("fs:change", &change_event) {
                            error!("Failed to emit fs:change event: {}", e);
                        }
                    }
                }
                Err(e) => {
                    warn!("Watch error (non-fatal): {}", e);
                }
            },
            Config::default()
                .with_poll_interval(Duration::from_secs(2))
                .with_compare_contents(false),
        )
        .map_err(|e| format!("Failed to create watcher: {}", e))?;

        watcher
            .watch(&dir_path, RecursiveMode::Recursive)
            .map_err(|e| format!("Failed to start watching: {}", e))?;

        watcher_state
            .watchers
            .lock()
            .insert(watch_id.clone(), watcher);
        info!(
            "Started watching: {} (id: {}) with {} exclude patterns",
            path,
            watch_id,
            exclude.len()
        );
    } else {
        info!("Reusing existing watcher for: {} (id: {})", path, watch_id);
    }

    Ok(())
}

#[tauri::command]
pub async fn fs_unwatch_directory(
    app: AppHandle,
    watch_id: String,
    path: Option<String>,
) -> Result<(), String> {
    let watcher_state = app.state::<Arc<FileWatcherState>>();

    if let Some(p) = &path {
        let normalized = PathBuf::from(p)
            .canonicalize()
            .unwrap_or(PathBuf::from(p))
            .to_string_lossy()
            .to_string();
        watcher_state.unregister_watch(&normalized, &watch_id);
    }

    if watcher_state.watchers.lock().remove(&watch_id).is_some() {
        info!("Stopped watching: {}", watch_id);
    }

    watcher_state.cleanup_debounce();

    Ok(())
}

#[tauri::command]
pub async fn fs_reveal_in_explorer(path: String) -> Result<(), String> {
    let file_path = PathBuf::from(&path);

    if !file_path.exists() {
        return Err(format!("Path does not exist: {}", path));
    }

    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .args(["/select,", &path])
            .spawn()
            .map_err(|e| format!("Failed to open explorer: {}", e))?;
    }

    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .args(["-R", &path])
            .spawn()
            .map_err(|e| format!("Failed to open Finder: {}", e))?;
    }

    #[cfg(target_os = "linux")]
    {
        let parent = file_path
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or(path.clone());

        std::process::Command::new("xdg-open")
            .arg(&parent)
            .spawn()
            .map_err(|e| format!("Failed to open file manager: {}", e))?;
    }

    info!("Revealed in explorer: {}", path);
    Ok(())
}

#[tauri::command]
pub async fn fs_open_with_default(path: String) -> Result<(), String> {
    open::that(&path).map_err(|e| format!("Failed to open file: {}", e))?;
    info!("Opened with default app: {}", path);
    Ok(())
}

/// Open a path with the system shell or default application
/// This is an alias for fs_open_with_default for terminal link compatibility
#[tauri::command]
pub async fn shell_open(path: String) -> Result<(), String> {
    open::that(&path).map_err(|e| format!("Failed to open: {}", e))?;
    info!("Shell opened: {}", path);
    Ok(())
}

#[tauri::command]
pub fn fs_get_home_dir() -> Result<String, String> {
    dirs::home_dir()
        .map(|p| p.to_string_lossy().to_string())
        .ok_or_else(|| "Could not determine home directory".to_string())
}

#[tauri::command]
pub fn fs_get_documents_dir() -> Result<String, String> {
    dirs::document_dir()
        .map(|p| p.to_string_lossy().to_string())
        .ok_or_else(|| "Could not determine documents directory".to_string())
}

#[tauri::command]
pub fn fs_get_desktop_dir() -> Result<String, String> {
    dirs::desktop_dir()
        .map(|p| p.to_string_lossy().to_string())
        .ok_or_else(|| "Could not determine desktop directory".to_string())
}

/// Get the default Cortex projects directory based on OS.
/// Windows: Documents\Cortex\Projects
/// macOS/Linux: ~/Documents/Cortex/Projects (or ~/Cortex/Projects if Documents doesn't exist)
#[tauri::command]
pub fn fs_get_default_projects_dir() -> Result<String, String> {
    let base = dirs::document_dir()
        .or_else(dirs::home_dir)
        .ok_or("Could not determine documents directory")?;

    let projects_dir = base.join("Cortex").join("Projects");
    Ok(projects_dir.to_string_lossy().to_string())
}

/// Create a new project directory in the default Cortex projects folder.
/// Returns the full path to the created project.
#[tauri::command]
pub fn fs_create_project(name: String) -> Result<String, String> {
    // Validate project name
    let name = name.trim();
    if name.is_empty() || name.len() > 100 {
        return Err("Project name must be 1-100 characters".to_string());
    }
    if !name
        .chars()
        .all(|c| c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' || c == '.')
    {
        return Err(
            "Project name can only contain letters, numbers, spaces, dots, dashes and underscores"
                .to_string(),
        );
    }

    // Get default projects dir
    let base = dirs::document_dir()
        .or_else(dirs::home_dir)
        .ok_or("Could not determine documents directory")?;

    let projects_dir = base.join("Cortex").join("Projects");
    let project_path = projects_dir.join(name);

    // Check if already exists
    if project_path.exists() {
        return Err(format!("Project '{}' already exists", name));
    }

    // Create directories
    std::fs::create_dir_all(&project_path)
        .map_err(|e| format!("Failed to create project directory: {}", e))?;

    info!("Created new project at: {}", project_path.to_string_lossy());
    Ok(project_path.to_string_lossy().to_string())
}

/// Project info for listing Cortex projects.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CortexProject {
    pub name: String,
    pub path: String,
    pub modified_at: i64,
}

/// List all projects in the Cortex projects directory.
#[tauri::command]
pub fn fs_list_cortex_projects() -> Result<Vec<CortexProject>, String> {
    let base = dirs::document_dir()
        .or_else(dirs::home_dir)
        .ok_or("Could not determine documents directory")?;

    let projects_dir = base.join("Cortex").join("Projects");

    // If the directory doesn't exist yet, return empty list
    if !projects_dir.exists() {
        return Ok(Vec::new());
    }

    let mut projects = Vec::new();

    let entries = std::fs::read_dir(&projects_dir)
        .map_err(|e| format!("Failed to read projects dir: {}", e))?;

    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();

            let modified_at = path
                .metadata()
                .and_then(|m| m.modified())
                .map(|t| {
                    t.duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_secs() as i64)
                        .unwrap_or(0)
                })
                .unwrap_or(0);

            projects.push(CortexProject {
                name,
                path: path.to_string_lossy().to_string(),
                modified_at,
            });
        }
    }

    // Sort by modified_at descending (newest first)
    projects.sort_by(|a, b| b.modified_at.cmp(&a.modified_at));

    Ok(projects)
}

#[tauri::command]
pub async fn fs_search_files(
    app: AppHandle,
    root_path: String,
    query: String,
    max_results: u32,
) -> Result<Vec<FileEntry>, String> {
    let root = PathBuf::from(&root_path);
    let query_lower = query.to_lowercase();
    let max = max_results as usize;
    let semaphore = app.state::<Arc<IoSemaphore>>();

    let results = Arc::new(Mutex::new(Vec::new()));
    search_files_parallel(
        root,
        query_lower,
        Arc::clone(&results),
        max,
        semaphore.get(),
    )
    .await?;

    let final_results = results.lock().clone();
    Ok(final_results)
}

fn search_files_parallel(
    dir: PathBuf,
    query: String,
    results: Arc<Mutex<Vec<FileEntry>>>,
    max: usize,
    semaphore: Arc<Semaphore>,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<(), String>> + Send>> {
    Box::pin(async move {
        if results.lock().len() >= max {
            return Ok(());
        }

        let _permit = match semaphore.clone().try_acquire_owned() {
            Ok(p) => p,
            Err(_) => return Ok(()),
        };

        let dir_clone = dir.clone();
        let entries: Vec<(PathBuf, String, bool)> = tokio::task::spawn_blocking(move || {
            let mut entries = Vec::new();
            if let Ok(read_dir) = std::fs::read_dir(&dir_clone) {
                for entry in read_dir.flatten() {
                    let path = entry.path();
                    let name = entry.file_name().to_string_lossy().to_string();

                    if name.starts_with('.') || should_ignore(&name) {
                        continue;
                    }

                    let is_dir = entry.file_type().map(|ft| ft.is_dir()).unwrap_or(false);
                    entries.push((path, name, is_dir));
                }
            }
            entries
        })
        .await
        .map_err(|e| format!("Task join error: {}", e))?;

        drop(_permit);

        let query_owned = query.clone();
        let matching: Vec<FileEntry> = entries
            .par_iter()
            .filter_map(|(path, name, is_dir)| {
                if name.to_lowercase().contains(&query_owned) {
                    let metadata = std::fs::metadata(path).ok();
                    Some(FileEntry {
                        name: name.clone(),
                        path: path.to_string_lossy().to_string(),
                        is_dir: *is_dir,
                        is_hidden: name.starts_with('.'),
                        is_symlink: std::fs::symlink_metadata(path)
                            .map(|m| m.file_type().is_symlink())
                            .unwrap_or(false),
                        size: metadata.as_ref().map(|m| m.len()),
                        modified_at: metadata
                            .and_then(|m| m.modified().ok())
                            .and_then(system_time_to_unix),
                        extension: get_extension(name),
                        children: None,
                    })
                } else {
                    None
                }
            })
            .collect();

        {
            let mut results_guard = results.lock();
            for entry in matching {
                if results_guard.len() >= max {
                    return Ok(());
                }
                results_guard.push(entry);
            }
        }

        let subdirs: Vec<PathBuf> = entries
            .into_iter()
            .filter(|(_, _, is_dir)| *is_dir)
            .map(|(path, _, _)| path)
            .collect();

        let mut join_set: JoinSet<Result<(), String>> = JoinSet::new();

        for subdir in subdirs {
            if results.lock().len() >= max {
                break;
            }

            let results_clone = Arc::clone(&results);
            let query_clone = query.clone();
            let sem_clone = Arc::clone(&semaphore);

            join_set.spawn(search_files_parallel(
                subdir,
                query_clone,
                results_clone,
                max,
                sem_clone,
            ));
        }

        while join_set.join_next().await.is_some() {}

        Ok(())
    })
}

#[tauri::command]
pub async fn fs_trash(app: AppHandle, path: String) -> Result<(), String> {
    let file_path = PathBuf::from(&path);

    // Validate path to prevent traversal attacks
    let validated_path = validate_path_for_delete(&file_path)?;

    if !validated_path.exists() {
        return Err(format!("Path does not exist: {}", path));
    }

    let cache = app.state::<Arc<DirectoryCache>>();
    if let Some(parent) = validated_path.parent() {
        cache.invalidate(&parent.to_string_lossy());
    }
    if validated_path.is_dir() {
        cache.invalidate_prefix(&path);
    }

    trash::delete(&validated_path).map_err(|e| format!("Failed to trash: {}", e))?;

    info!("Trashed: {}", path);
    Ok(())
}

// ============================================================================
// Content Search Types
// ============================================================================

#[derive(Debug, Clone, Serialize)]
pub struct SearchMatch {
    pub line: u32,
    pub column: u32,
    pub text: String,
    #[serde(rename = "matchStart")]
    pub match_start: u32,
    #[serde(rename = "matchEnd")]
    pub match_end: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct SearchResult {
    pub file: String,
    pub matches: Vec<SearchMatch>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ContentSearchResponse {
    pub results: Vec<SearchResult>,
    #[serde(rename = "totalMatches")]
    pub total_matches: u32,
    #[serde(rename = "filesSearched")]
    pub files_searched: u32,
}

// ============================================================================
// Content Search Implementation
// ============================================================================

/// Ripgrep JSON message types for parsing
#[derive(Debug, Deserialize)]
#[serde(tag = "type")]
enum RgMessage {
    #[serde(rename = "match")]
    Match { data: RgMatchData },
    #[serde(rename = "begin")]
    Begin { data: RgBeginData },
    #[serde(rename = "end")]
    End { data: RgEndData },
    #[serde(rename = "summary")]
    Summary { data: RgSummaryData },
}

#[derive(Debug, Deserialize)]
struct RgMatchData {
    path: RgText,
    lines: RgText,
    line_number: u32,
    submatches: Vec<RgSubmatch>,
}

#[derive(Debug, Deserialize)]
struct RgBeginData {
    path: RgText,
}

#[derive(Debug, Deserialize)]
struct RgEndData {
    path: RgText,
    stats: Option<RgStats>,
}

#[derive(Debug, Deserialize)]
struct RgSummaryData {
    stats: RgStats,
}

#[derive(Debug, Deserialize)]
struct RgStats {
    matched_lines: u64,
    searches: u64,
}

#[derive(Debug, Deserialize)]
struct RgText {
    text: String,
}

#[derive(Debug, Deserialize)]
struct RgSubmatch {
    #[serde(rename = "match")]
    match_text: RgText,
    start: u32,
    end: u32,
}

/// Try to execute ripgrep for content search. Returns None if ripgrep is not available
/// or if execution fails, allowing fallback to the regex-based implementation.
fn try_ripgrep_search(
    path: &str,
    query: &str,
    case_sensitive: bool,
    use_regex: bool,
    whole_word: bool,
    include_patterns: &[String],
    exclude_patterns: &[String],
    max_results: usize,
) -> Option<ContentSearchResponse> {
    use std::collections::HashMap;
    use std::process::Command;

    // Build the ripgrep command
    let mut cmd = Command::new("rg");

    // JSON output for parsing
    cmd.arg("--json");
    cmd.arg("--line-number");

    // Case sensitivity
    if case_sensitive {
        cmd.arg("--case-sensitive");
    } else {
        cmd.arg("--ignore-case");
    }

    // Word matching
    if whole_word {
        cmd.arg("--word-regexp");
    }

    // Regex vs fixed string
    if use_regex {
        cmd.arg("--regexp");
    } else {
        cmd.arg("--fixed-strings");
    }
    cmd.arg(query);

    // Add include patterns (glob style)
    for pattern in include_patterns {
        if pattern.starts_with("*.") {
            // Convert *.ext to ripgrep glob
            cmd.arg("--glob").arg(pattern);
        } else if !pattern.is_empty() {
            cmd.arg("--glob").arg(format!("*{}*", pattern));
        }
    }

    // Add exclude patterns
    for pattern in exclude_patterns {
        if !pattern.is_empty() {
            cmd.arg("--glob").arg(format!("!**{}**", pattern));
            cmd.arg("--glob").arg(format!("!{}", pattern));
        }
    }

    // Skip binary files
    cmd.arg("--binary");
    cmd.arg("never");

    // Set max line length to avoid memory issues with minified files
    cmd.arg("--max-columns").arg("10000");

    // Don't follow symlinks for safety
    cmd.arg("--no-follow");

    // Search path
    cmd.arg(path);

    // Execute and capture output
    let output = match cmd.output() {
        Ok(output) => output,
        Err(e) => {
            // ripgrep not available or execution failed
            info!("ripgrep not available, falling back to regex search: {}", e);
            return None;
        }
    };

    // ripgrep returns exit code 1 when no matches found (which is fine)
    // Exit code 2+ indicates an error
    if !output.status.success() && output.status.code() != Some(1) {
        warn!("ripgrep returned error status: {:?}", output.status);
        return None;
    }

    // Parse JSON lines output
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut file_matches: HashMap<String, Vec<SearchMatch>> = HashMap::new();
    let mut total_matches: u32 = 0;
    let mut files_searched: u32 = 0;

    for line in stdout.lines() {
        if total_matches as usize >= max_results {
            break;
        }

        let msg: RgMessage = match serde_json::from_str(line) {
            Ok(m) => m,
            Err(_) => continue,
        };

        match msg {
            RgMessage::Match { data } => {
                let file_path = data.path.text.clone();
                let line_text = data.lines.text.trim_end_matches('\n').to_string();

                // Process each submatch
                for submatch in data.submatches {
                    if total_matches as usize >= max_results {
                        break;
                    }

                    let search_match = SearchMatch {
                        line: data.line_number,
                        column: submatch.start + 1,
                        text: line_text.clone(),
                        match_start: submatch.start,
                        match_end: submatch.end,
                    };

                    file_matches
                        .entry(file_path.clone())
                        .or_insert_with(Vec::new)
                        .push(search_match);

                    total_matches += 1;
                }
            }
            RgMessage::End { data } => {
                if data.stats.is_some() {
                    files_searched += 1;
                }
            }
            RgMessage::Summary { data } => {
                files_searched = data.stats.searches as u32;
            }
            _ => {}
        }
    }

    // Convert HashMap to Vec<SearchResult>
    let results: Vec<SearchResult> = file_matches
        .into_iter()
        .map(|(file, matches)| SearchResult { file, matches })
        .collect();

    info!(
        "ripgrep search completed: {} matches in {} files",
        total_matches,
        results.len()
    );

    Some(ContentSearchResponse {
        results,
        total_matches,
        files_searched,
    })
}

fn should_skip_for_search(name: &str) -> bool {
    let skip_dirs = [
        "node_modules",
        ".git",
        "target",
        "dist",
        "build",
        ".next",
        "__pycache__",
        ".pytest_cache",
        ".mypy_cache",
        "venv",
        ".venv",
        "coverage",
        ".coverage",
        ".nyc_output",
        ".cache",
        ".parcel-cache",
    ];
    let skip_extensions = [
        "png", "jpg", "jpeg", "gif", "ico", "svg", "webp", "bmp", "mp3", "mp4", "wav", "avi",
        "mov", "mkv", "webm", "zip", "tar", "gz", "rar", "7z", "bz2", "exe", "dll", "so", "dylib",
        "bin", "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "woff", "woff2", "ttf", "otf",
        "eot", "lock", "map",
    ];

    // Skip directories
    if skip_dirs.iter().any(|d| name == *d) {
        return true;
    }

    // Skip binary/media files by extension
    if let Some(ext) = name.rsplit('.').next() {
        if skip_extensions.iter().any(|e| ext.eq_ignore_ascii_case(e)) {
            return true;
        }
    }

    false
}

#[tauri::command]
pub async fn fs_search_content(
    path: String,
    query: String,
    case_sensitive: Option<bool>,
    regex: Option<bool>,
    whole_word: Option<bool>,
    include: Option<String>,
    exclude: Option<String>,
    max_results: Option<u32>,
) -> Result<ContentSearchResponse, String> {
    use std::fs::File;
    use std::io::{BufRead, BufReader};

    let root = PathBuf::from(&path);
    if !root.exists() {
        return Err(format!("Path does not exist: {}", path));
    }

    let case_sensitive = case_sensitive.unwrap_or(false);
    let use_regex = regex.unwrap_or(false);
    let whole_word = whole_word.unwrap_or(false);
    let max = max_results.unwrap_or(1000) as usize;

    // Parse exclude patterns
    let exclude_patterns: Vec<String> = exclude
        .unwrap_or_else(|| "node_modules, .git, dist, build".to_string())
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    // Parse include patterns (glob-style)
    let include_patterns: Vec<String> = include
        .unwrap_or_default()
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    // Try ripgrep first for better performance on large codebases
    if let Some(result) = try_ripgrep_search(
        &path,
        &query,
        case_sensitive,
        use_regex,
        whole_word,
        &include_patterns,
        &exclude_patterns,
        max,
    ) {
        return Ok(result);
    }

    // Fallback to Rust regex search if ripgrep is not available
    info!("Using fallback regex search");

    // Build regex pattern
    let search_pattern = if use_regex {
        query.clone()
    } else {
        regex::escape(&query)
    };

    let search_pattern = if whole_word {
        format!(r"\b{}\b", search_pattern)
    } else {
        search_pattern
    };

    let re = if case_sensitive {
        regex::Regex::new(&search_pattern)
    } else {
        regex::RegexBuilder::new(&search_pattern)
            .case_insensitive(true)
            .build()
    }
    .map_err(|e| format!("Invalid search pattern: {}", e))?;

    let mut results: Vec<SearchResult> = Vec::new();
    let mut total_matches: u32 = 0;
    let mut files_searched: u32 = 0;

    // Recursive search function
    fn search_dir(
        dir: &Path,
        re: &regex::Regex,
        results: &mut Vec<SearchResult>,
        total_matches: &mut u32,
        files_searched: &mut u32,
        max: usize,
        exclude_patterns: &[String],
        include_patterns: &[String],
    ) -> Result<(), String> {
        let entries =
            std::fs::read_dir(dir).map_err(|e| format!("Failed to read directory: {}", e))?;

        for entry in entries.flatten() {
            if *total_matches as usize >= max {
                break;
            }

            let path = entry.path();
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();

            // Skip hidden files and excluded patterns
            if name.starts_with('.') {
                continue;
            }

            if should_skip_for_search(&name) {
                continue;
            }

            // Check exclude patterns
            let path_str = path.to_string_lossy();
            if exclude_patterns.iter().any(|p| path_str.contains(p)) {
                continue;
            }

            if path.is_dir() {
                search_dir(
                    &path,
                    re,
                    results,
                    total_matches,
                    files_searched,
                    max,
                    exclude_patterns,
                    include_patterns,
                )?;
            } else if path.is_file() {
                // Check include patterns if specified
                if !include_patterns.is_empty() {
                    let matches_include = include_patterns.iter().any(|pattern| {
                        if pattern.starts_with("*.") {
                            let ext = &pattern[2..];
                            name.ends_with(&format!(".{}", ext))
                        } else {
                            name.contains(pattern)
                        }
                    });
                    if !matches_include {
                        continue;
                    }
                }

                // Try to read file as text
                if let Ok(file) = File::open(&path) {
                    *files_searched += 1;
                    let reader = BufReader::new(file);
                    let mut file_matches = Vec::new();

                    for (line_num, line_result) in reader.lines().enumerate() {
                        if *total_matches as usize >= max {
                            break;
                        }

                        if let Ok(line) = line_result {
                            // Skip very long lines (likely minified/binary)
                            if line.len() > 10000 {
                                continue;
                            }

                            for mat in re.find_iter(&line) {
                                file_matches.push(SearchMatch {
                                    line: (line_num + 1) as u32,
                                    column: (mat.start() + 1) as u32,
                                    text: line.clone(),
                                    match_start: mat.start() as u32,
                                    match_end: mat.end() as u32,
                                });
                                *total_matches += 1;

                                if *total_matches as usize >= max {
                                    break;
                                }
                            }
                        }
                    }

                    if !file_matches.is_empty() {
                        results.push(SearchResult {
                            file: path.to_string_lossy().to_string(),
                            matches: file_matches,
                        });
                    }
                }
            }
        }

        Ok(())
    }

    search_dir(
        &root,
        &re,
        &mut results,
        &mut total_matches,
        &mut files_searched,
        max,
        &exclude_patterns,
        &include_patterns,
    )?;

    Ok(ContentSearchResponse {
        results,
        total_matches,
        files_searched,
    })
}

// ============================================================================
// Line Ending Detection and Conversion
// ============================================================================

/// Line ending types
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum LineEnding {
    LF,
    CRLF,
    CR,
    Mixed,
}

/// Detect the line ending style of a file
#[tauri::command]
pub fn fs_detect_eol(path: String) -> Result<String, String> {
    let content = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;

    // Count different line ending types
    let crlf_count = content.matches("\r\n").count();
    // LF count is total \n minus the ones that are part of \r\n
    let lf_count = content.matches('\n').count().saturating_sub(crlf_count);
    // CR count is total \r minus the ones that are part of \r\n
    let cr_count = content.matches('\r').count().saturating_sub(crlf_count);

    let eol = if crlf_count > 0 && lf_count == 0 && cr_count == 0 {
        "CRLF"
    } else if lf_count > 0 && crlf_count == 0 && cr_count == 0 {
        "LF"
    } else if cr_count > 0 && crlf_count == 0 && lf_count == 0 {
        "CR"
    } else if crlf_count == 0 && lf_count == 0 && cr_count == 0 {
        // No line endings found (single line file or empty)
        // Default to LF on Unix, CRLF on Windows
        #[cfg(windows)]
        {
            "CRLF"
        }
        #[cfg(not(windows))]
        {
            "LF"
        }
    } else {
        "Mixed"
    };

    Ok(eol.to_string())
}

/// Convert line endings of a file to the specified style
#[tauri::command]
pub fn fs_convert_eol(path: String, target_eol: String) -> Result<(), String> {
    let content = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;

    // Normalize to LF first by replacing all line endings
    let normalized = content
        .replace("\r\n", "\n") // CRLF -> LF
        .replace('\r', "\n"); // CR -> LF

    // Convert to target line ending
    let converted = match target_eol.as_str() {
        "CRLF" => normalized.replace('\n', "\r\n"),
        "CR" => normalized.replace('\n', "\r"),
        _ => normalized, // LF (default)
    };

    std::fs::write(&path, converted).map_err(|e| e.to_string())?;

    info!("Converted line endings of {} to {}", path, target_eol);
    Ok(())
}

// ============================================================================
// File Encoding Detection and Conversion
// ============================================================================

/// Detect the encoding of a file
#[tauri::command]
pub fn fs_detect_encoding(path: String) -> Result<String, String> {
    let bytes = std::fs::read(&path).map_err(|e| format!("Failed to read file: {}", e))?;

    // Check for BOM first
    if let Some((encoding, _)) = encoding_rs::Encoding::for_bom(&bytes) {
        return Ok(encoding.name().to_string());
    }

    // Use chardetng for detection if no BOM
    let mut detector = chardetng::EncodingDetector::new();
    detector.feed(&bytes, true);
    let encoding = detector.guess(None, true);

    Ok(encoding.name().to_string())
}

/// Read a file with a specific encoding
#[tauri::command]
pub async fn fs_read_file_with_encoding(path: String, encoding: String) -> Result<String, String> {
    let bytes = tokio::fs::read(&path)
        .await
        .map_err(|e| format!("Failed to read file: {}", e))?;

    let encoding_type =
        encoding_rs::Encoding::for_label(encoding.as_bytes()).unwrap_or(encoding_rs::UTF_8);

    let (content, _, had_errors) = encoding_type.decode(&bytes);

    if had_errors {
        warn!(
            "Encoding errors detected while reading file {} with encoding {}",
            path, encoding
        );
    }

    Ok(content.into_owned())
}

/// Write a file with a specific encoding
#[tauri::command]
pub async fn fs_write_file_with_encoding(
    app: AppHandle,
    path: String,
    content: String,
    encoding: String,
) -> Result<(), String> {
    let file_path = PathBuf::from(&path);

    // Ensure parent directory exists
    if let Some(parent) = file_path.parent() {
        if !parent.exists() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|e| format!("Failed to create directory: {}", e))?;
        }

        // Invalidate cache
        let cache = app.state::<Arc<DirectoryCache>>();
        cache.invalidate(&parent.to_string_lossy());
    }

    let encoding_type =
        encoding_rs::Encoding::for_label(encoding.as_bytes()).unwrap_or(encoding_rs::UTF_8);

    let (bytes, _, had_errors) = encoding_type.encode(&content);

    if had_errors {
        warn!(
            "Encoding errors detected while writing file {} with encoding {}",
            path, encoding
        );
    }

    tokio::fs::write(&file_path, &*bytes)
        .await
        .map_err(|e| format!("Failed to write file: {}", e))?;

    info!("Wrote file with encoding {}: {}", encoding, path);
    Ok(())
}

/// Get list of supported encodings
#[tauri::command]
pub fn fs_get_supported_encodings() -> Vec<String> {
    vec![
        "UTF-8".to_string(),
        "UTF-16LE".to_string(),
        "UTF-16BE".to_string(),
        "windows-1252".to_string(),
        "ISO-8859-1".to_string(),
        "ISO-8859-2".to_string(),
        "ISO-8859-15".to_string(),
        "Shift_JIS".to_string(),
        "EUC-JP".to_string(),
        "ISO-2022-JP".to_string(),
        "GBK".to_string(),
        "gb18030".to_string(),
        "Big5".to_string(),
        "EUC-KR".to_string(),
        "KOI8-R".to_string(),
        "KOI8-U".to_string(),
        "macintosh".to_string(),
        "IBM866".to_string(),
        "windows-1250".to_string(),
        "windows-1251".to_string(),
        "windows-1253".to_string(),
        "windows-1254".to_string(),
        "windows-1255".to_string(),
        "windows-1256".to_string(),
        "windows-1257".to_string(),
        "windows-1258".to_string(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_hidden() {
        assert!(is_hidden(".gitignore", Path::new(".gitignore")));
        assert!(is_hidden(".env", Path::new(".env")));
        assert!(!is_hidden("README.md", Path::new("README.md")));
    }

    #[test]
    fn test_should_ignore() {
        assert!(should_ignore("node_modules"));
        assert!(should_ignore("target"));
        assert!(should_ignore(".git"));
        assert!(!should_ignore("src"));
        assert!(!should_ignore("lib"));
    }

    #[test]
    fn test_get_extension() {
        assert_eq!(get_extension("file.ts"), Some("ts".to_string()));
        assert_eq!(get_extension("file.test.tsx"), Some("tsx".to_string()));
        assert_eq!(get_extension("Makefile"), None);
    }

    #[test]
    fn test_directory_cache() {
        let cache = DirectoryCache::new();

        let entries = vec![FileEntry {
            name: "test.txt".to_string(),
            path: "/test/test.txt".to_string(),
            is_dir: false,
            is_hidden: false,
            is_symlink: false,
            size: Some(100),
            modified_at: Some(1234567890),
            extension: Some("txt".to_string()),
            children: None,
        }];

        cache.insert("/test".to_string(), entries.clone());

        let cached = cache.get("/test");
        assert!(cached.is_some());
        assert_eq!(cached.unwrap().len(), 1);

        cache.invalidate("/test");
        assert!(cache.get("/test").is_none());
    }

    #[test]
    fn test_parallel_sort() {
        let mut entries = vec![
            FileEntry {
                name: "zebra.txt".to_string(),
                path: "/zebra.txt".to_string(),
                is_dir: false,
                is_hidden: false,
                is_symlink: false,
                size: Some(100),
                modified_at: None,
                extension: Some("txt".to_string()),
                children: None,
            },
            FileEntry {
                name: "src".to_string(),
                path: "/src".to_string(),
                is_dir: true,
                is_hidden: false,
                is_symlink: false,
                size: None,
                modified_at: None,
                extension: None,
                children: None,
            },
            FileEntry {
                name: "alpha.txt".to_string(),
                path: "/alpha.txt".to_string(),
                is_dir: false,
                is_hidden: false,
                is_symlink: false,
                size: Some(50),
                modified_at: None,
                extension: Some("txt".to_string()),
                children: None,
            },
        ];

        parallel_sort_entries(&mut entries);

        assert_eq!(entries[0].name, "src");
        assert_eq!(entries[1].name, "alpha.txt");
        assert_eq!(entries[2].name, "zebra.txt");
    }
}

// ============================================================================
// Workspace Edit Support
// ============================================================================

/// A text edit range with line/character positions
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextEditPosition {
    pub line: u32,
    pub character: u32,
}

/// A range defined by start and end positions
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextEditRange {
    pub start: TextEditPosition,
    pub end: TextEditPosition,
}

/// A single text edit operation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextEdit {
    pub range: TextEditRange,
    pub new_text: String,
}

/// Apply a set of text edits to a file
///
/// This command is used by refactoring features (like Rename Symbol) to apply
/// multiple text edits to a file atomically. The edits are applied in reverse
/// order (bottom to top) to maintain correct positions.
#[tauri::command]
pub async fn apply_workspace_edit(uri: String, edits: Vec<TextEdit>) -> Result<(), String> {
    // Convert file:// URI to path
    let file_path = uri
        .strip_prefix("file://")
        .unwrap_or(&uri);

    tracing::debug!(
        "Applying {} workspace edits to {}",
        edits.len(),
        file_path
    );

    // Read the file content
    let content = tokio::fs::read_to_string(file_path)
        .await
        .map_err(|e| format!("Failed to read file '{}': {}", file_path, e))?;

    // Split into lines for editing
    let mut lines: Vec<String> = content.lines().map(|s| s.to_string()).collect();

    // Sort edits in reverse order (bottom to top) to maintain positions
    let mut sorted_edits = edits;
    sorted_edits.sort_by(|a, b| {
        if a.range.start.line != b.range.start.line {
            b.range.start.line.cmp(&a.range.start.line)
        } else {
            b.range.start.character.cmp(&a.range.start.character)
        }
    });

    // Apply each edit
    for edit in sorted_edits {
        let start_line = edit.range.start.line as usize;
        let end_line = edit.range.end.line as usize;
        let start_char = edit.range.start.character as usize;
        let end_char = edit.range.end.character as usize;

        // Ensure line indices are valid
        if start_line >= lines.len() {
            // Edit is past end of file - append new lines if needed
            while lines.len() <= start_line {
                lines.push(String::new());
            }
        }

        if start_line == end_line {
            // Single line edit
            let line = lines.get_mut(start_line).ok_or_else(|| {
                format!("Invalid line index: {}", start_line)
            })?;

            let safe_start = start_char.min(line.len());
            let safe_end = end_char.min(line.len());

            let new_line = format!(
                "{}{}{}",
                &line[..safe_start],
                &edit.new_text,
                &line[safe_end..]
            );
            *line = new_line;
        } else {
            // Multi-line edit
            let first_line = lines.get(start_line).cloned().unwrap_or_default();
            let last_line = lines.get(end_line).cloned().unwrap_or_default();

            let safe_start = start_char.min(first_line.len());
            let safe_end = end_char.min(last_line.len());

            let new_content = format!(
                "{}{}{}",
                &first_line[..safe_start],
                &edit.new_text,
                &last_line[safe_end..]
            );

            // Remove the lines in the range and insert the new content
            let range_end = (end_line + 1).min(lines.len());
            lines.drain(start_line..range_end);

            // Insert new lines
            let new_lines: Vec<String> = new_content.lines().map(|s| s.to_string()).collect();
            for (i, line) in new_lines.into_iter().enumerate() {
                lines.insert(start_line + i, line);
            }
        }
    }

    // Join lines and write back
    let new_content = lines.join("\n");

    // Preserve trailing newline if original had one
    let final_content = if content.ends_with('\n') && !new_content.ends_with('\n') {
        format!("{}\n", new_content)
    } else {
        new_content
    };

    tokio::fs::write(file_path, final_content)
        .await
        .map_err(|e| format!("Failed to write file '{}': {}", file_path, e))?;

    tracing::info!("Successfully applied workspace edits to {}", file_path);

    Ok(())
}
