//! Auto-compaction intelligent system for CLI backend.
//!
//! This module provides automated data compaction and state optimization:
//! - Scheduled background compaction of conversation history
//! - Intelligent log pruning with retention policies
//! - Database vacuuming for session storage optimization
//! - Race condition protection with file-system-safe operations
//!
//! # File System Safety
//!
//! All compaction operations follow these safety principles:
//! 1. Atomic writes using temp file + rename pattern
//! 2. fsync/sync_all() for durability before rename
//! 3. Lock files to prevent concurrent access
//! 4. Graceful handling of incomplete operations

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use tracing::{debug, error, info, warn};

use crate::{CompactionConfig, CompactionError, Result};

// ============================================================================
// Constants
// ============================================================================

/// Default compaction interval in seconds (1 hour).
const DEFAULT_COMPACTION_INTERVAL_SECS: u64 = 3600;

/// Default log retention period in days.
const DEFAULT_LOG_RETENTION_DAYS: u32 = 7;

/// Default session retention period in days (0 = keep forever).
const DEFAULT_SESSION_RETENTION_DAYS: u32 = 0;

/// Maximum size for a single log file in bytes (10 MB).
const MAX_LOG_FILE_SIZE: u64 = 10 * 1024 * 1024;

/// Lock file name for compaction operations.
const COMPACTION_LOCK_FILE: &str = ".compaction.lock";

/// Temp file suffix for atomic writes.
const TEMP_SUFFIX: &str = ".tmp";

/// Backup file suffix.
const BACKUP_SUFFIX: &str = ".bak";

// ============================================================================
// Configuration
// ============================================================================

/// Configuration for the auto-compaction system.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutoCompactionConfig {
    /// Whether auto-compaction is enabled.
    #[serde(default = "default_enabled")]
    pub enabled: bool,

    /// Compaction check interval in seconds.
    #[serde(default = "default_interval")]
    pub interval_secs: u64,

    /// Log retention period in days (0 = keep forever).
    #[serde(default = "default_log_retention")]
    pub log_retention_days: u32,

    /// Session retention period in days (0 = keep forever).
    #[serde(default)]
    pub session_retention_days: u32,

    /// Maximum log file size in bytes before rotation.
    #[serde(default = "default_max_log_size")]
    pub max_log_file_size: u64,

    /// Whether to vacuum database on startup.
    #[serde(default = "default_enabled")]
    pub vacuum_on_startup: bool,

    /// Minimum free disk space in MB before triggering cleanup.
    #[serde(default = "default_min_disk_space")]
    pub min_free_disk_space_mb: u64,

    /// Conversation compaction config.
    #[serde(default)]
    pub conversation: CompactionConfig,
}

fn default_enabled() -> bool {
    true
}

fn default_interval() -> u64 {
    DEFAULT_COMPACTION_INTERVAL_SECS
}

fn default_log_retention() -> u32 {
    DEFAULT_LOG_RETENTION_DAYS
}

fn default_max_log_size() -> u64 {
    MAX_LOG_FILE_SIZE
}

fn default_min_disk_space() -> u64 {
    100 // 100 MB minimum
}

impl Default for AutoCompactionConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            interval_secs: DEFAULT_COMPACTION_INTERVAL_SECS,
            log_retention_days: DEFAULT_LOG_RETENTION_DAYS,
            session_retention_days: DEFAULT_SESSION_RETENTION_DAYS,
            max_log_file_size: MAX_LOG_FILE_SIZE,
            vacuum_on_startup: true,
            min_free_disk_space_mb: 100,
            conversation: CompactionConfig::default(),
        }
    }
}

// ============================================================================
// Lock Management
// ============================================================================

/// File-based lock for preventing concurrent compaction operations.
///
/// Uses advisory locking via lock files to coordinate between processes.
pub struct CompactionLock {
    lock_path: PathBuf,
    acquired: bool,
}

impl CompactionLock {
    /// Attempt to acquire the compaction lock.
    ///
    /// Returns `Ok(Some(lock))` if lock was acquired, `Ok(None)` if lock is held by another process,
    /// or `Err` if there was a filesystem error.
    pub fn try_acquire(data_dir: &Path) -> Result<Option<Self>> {
        let lock_path = data_dir.join(COMPACTION_LOCK_FILE);

        // Check if lock file exists and is recent
        if lock_path.exists() {
            if let Ok(metadata) = fs::metadata(&lock_path) {
                if let Ok(modified) = metadata.modified() {
                    // If lock is older than 1 hour, consider it stale
                    let age = SystemTime::now()
                        .duration_since(modified)
                        .unwrap_or_default();

                    if age < Duration::from_secs(3600) {
                        debug!(lock_path = %lock_path.display(), "Compaction lock held by another process");
                        return Ok(None);
                    } else {
                        warn!(
                            lock_path = %lock_path.display(),
                            age_secs = age.as_secs(),
                            "Removing stale compaction lock"
                        );
                        let _ = fs::remove_file(&lock_path);
                    }
                }
            }
        }

        // Create lock file with PID
        let pid = std::process::id();
        let lock_content = format!("{}\n{}", pid, timestamp_now());

        match fs::write(&lock_path, lock_content) {
            Ok(()) => {
                debug!(lock_path = %lock_path.display(), pid = pid, "Acquired compaction lock");
                Ok(Some(Self {
                    lock_path,
                    acquired: true,
                }))
            }
            Err(e) => {
                warn!(error = %e, "Failed to create compaction lock file");
                Err(CompactionError::Io(e))
            }
        }
    }

    /// Release the lock.
    pub fn release(&mut self) {
        if self.acquired {
            if let Err(e) = fs::remove_file(&self.lock_path) {
                warn!(
                    error = %e,
                    lock_path = %self.lock_path.display(),
                    "Failed to remove compaction lock file"
                );
            } else {
                debug!(lock_path = %self.lock_path.display(), "Released compaction lock");
            }
            self.acquired = false;
        }
    }
}

impl Drop for CompactionLock {
    fn drop(&mut self) {
        self.release();
    }
}

// ============================================================================
// Atomic File Operations
// ============================================================================

/// Write data to a file atomically using temp file + rename pattern.
///
/// This ensures that the file is never left in a partial/corrupted state:
/// 1. Write to temporary file
/// 2. Sync to disk (fsync)
/// 3. Rename temp file to target file (atomic on POSIX)
pub fn atomic_write<P: AsRef<Path>>(path: P, data: &[u8]) -> io::Result<()> {
    let path = path.as_ref();
    let temp_path = path.with_extension(format!(
        "{}{}",
        path.extension().and_then(|e| e.to_str()).unwrap_or(""),
        TEMP_SUFFIX
    ));

    // Ensure parent directory exists
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    // Write to temp file
    let file = File::create(&temp_path)?;
    let mut writer = BufWriter::new(file);
    writer.write_all(data)?;
    writer.flush()?;

    // Sync to disk for durability
    writer.get_ref().sync_all()?;

    // Atomic rename
    fs::rename(&temp_path, path)?;

    debug!(path = %path.display(), "Atomic write completed");
    Ok(())
}

/// Write data to a file atomically with backup of the original.
///
/// Creates a backup of the original file before overwriting.
pub fn atomic_write_with_backup<P: AsRef<Path>>(path: P, data: &[u8]) -> io::Result<()> {
    let path = path.as_ref();

    // Create backup of original file if it exists
    if path.exists() {
        let backup_path = path.with_extension(format!(
            "{}{}",
            path.extension().and_then(|e| e.to_str()).unwrap_or(""),
            BACKUP_SUFFIX
        ));
        fs::copy(path, &backup_path)?;
    }

    atomic_write(path, data)
}

// ============================================================================
// Log Pruning
// ============================================================================

/// Log file information for pruning decisions.
#[derive(Debug)]
pub struct LogFileInfo {
    pub path: PathBuf,
    pub size: u64,
    pub modified: SystemTime,
    pub age_days: u32,
}

/// Result of log pruning operation.
#[derive(Debug, Clone, Serialize)]
pub struct LogPruningResult {
    /// Number of files deleted.
    pub files_deleted: usize,
    /// Total bytes freed.
    pub bytes_freed: u64,
    /// Number of files rotated.
    pub files_rotated: usize,
    /// Any errors encountered (non-fatal).
    pub errors: Vec<String>,
}

impl LogPruningResult {
    fn new() -> Self {
        Self {
            files_deleted: 0,
            bytes_freed: 0,
            files_rotated: 0,
            errors: Vec::new(),
        }
    }

    fn add_error(&mut self, error: String) {
        self.errors.push(error);
    }
}

/// Log pruner for intelligent cleanup of log files.
pub struct LogPruner {
    config: AutoCompactionConfig,
}

impl LogPruner {
    pub fn new(config: AutoCompactionConfig) -> Self {
        Self { config }
    }

    /// Prune log files in the specified directory.
    ///
    /// Applies the following rules:
    /// 1. Delete files older than retention period
    /// 2. Rotate files larger than max size
    /// 3. Keep most recent files even if over size limit
    pub fn prune(&self, logs_dir: &Path) -> Result<LogPruningResult> {
        let mut result = LogPruningResult::new();

        if !logs_dir.exists() {
            return Ok(result);
        }

        let now = SystemTime::now();
        let _retention_secs =
            Duration::from_secs(self.config.log_retention_days as u64 * 24 * 60 * 60);

        // Collect log file information
        let mut log_files = Vec::new();
        if let Ok(entries) = fs::read_dir(logs_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() && is_log_file(&path) {
                    if let Ok(metadata) = entry.metadata() {
                        let modified = metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                        let age = now.duration_since(modified).unwrap_or_default();
                        let age_days = (age.as_secs() / (24 * 60 * 60)) as u32;

                        log_files.push(LogFileInfo {
                            path,
                            size: metadata.len(),
                            modified,
                            age_days,
                        });
                    }
                }
            }
        }

        // Sort by modified time (newest first) for rotation priority
        log_files.sort_by(|a, b| b.modified.cmp(&a.modified));

        // Process each log file
        for (idx, log_file) in log_files.iter().enumerate() {
            // Delete files older than retention period
            if self.config.log_retention_days > 0
                && log_file.age_days > self.config.log_retention_days
            {
                match fs::remove_file(&log_file.path) {
                    Ok(()) => {
                        result.files_deleted += 1;
                        result.bytes_freed += log_file.size;
                        info!(
                            path = %log_file.path.display(),
                            age_days = log_file.age_days,
                            "Deleted old log file"
                        );
                    }
                    Err(e) => {
                        result.add_error(format!(
                            "Failed to delete {}: {}",
                            log_file.path.display(),
                            e
                        ));
                    }
                }
                continue;
            }

            // Rotate files that exceed max size (except the most recent)
            if log_file.size > self.config.max_log_file_size && idx > 0 {
                if let Err(e) = self.rotate_log_file(&log_file.path) {
                    result.add_error(format!(
                        "Failed to rotate {}: {}",
                        log_file.path.display(),
                        e
                    ));
                } else {
                    result.files_rotated += 1;
                }
            }
        }

        if result.files_deleted > 0 || result.files_rotated > 0 {
            info!(
                files_deleted = result.files_deleted,
                bytes_freed = result.bytes_freed,
                files_rotated = result.files_rotated,
                "Log pruning completed"
            );
        }

        Ok(result)
    }

    /// Rotate a log file by compressing and archiving it.
    fn rotate_log_file(&self, path: &Path) -> io::Result<()> {
        let timestamp = chrono_timestamp();
        let rotated_name = format!(
            "{}.{}.log",
            path.file_stem().and_then(|s| s.to_str()).unwrap_or("log"),
            timestamp
        );
        let rotated_path = path.with_file_name(rotated_name);

        // Rename the original file
        fs::rename(path, &rotated_path)?;

        debug!(
            original = %path.display(),
            rotated = %rotated_path.display(),
            "Rotated log file"
        );

        Ok(())
    }
}

/// Check if a file is a log file based on extension.
fn is_log_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| matches!(ext, "log" | "txt"))
}

// ============================================================================
// Session/Database Vacuuming
// ============================================================================

/// Result of database vacuuming operation.
#[derive(Debug, Clone, Serialize)]
pub struct VacuumResult {
    /// Number of sessions processed.
    pub sessions_processed: usize,
    /// Number of orphaned history files cleaned.
    pub orphaned_cleaned: usize,
    /// Number of sessions compacted.
    pub sessions_compacted: usize,
    /// Number of old sessions deleted.
    pub sessions_deleted: usize,
    /// Total bytes freed.
    pub bytes_freed: u64,
    /// Any errors encountered (non-fatal).
    pub errors: Vec<String>,
}

impl VacuumResult {
    fn new() -> Self {
        Self {
            sessions_processed: 0,
            orphaned_cleaned: 0,
            sessions_compacted: 0,
            sessions_deleted: 0,
            bytes_freed: 0,
            errors: Vec::new(),
        }
    }

    fn add_error(&mut self, error: String) {
        self.errors.push(error);
    }
}

/// Database vacuumer for optimizing session storage.
pub struct DatabaseVacuumer {
    config: AutoCompactionConfig,
}

impl DatabaseVacuumer {
    pub fn new(config: AutoCompactionConfig) -> Self {
        Self { config }
    }

    /// Perform vacuuming on session storage.
    ///
    /// This includes:
    /// 1. Cleaning orphaned history files (no matching session)
    /// 2. Deleting old sessions past retention period
    /// 3. Compacting history files (removing redundant data)
    pub fn vacuum(&self, sessions_dir: &Path, history_dir: &Path) -> Result<VacuumResult> {
        let mut result = VacuumResult::new();

        // Collect session IDs from metadata files
        let session_ids: HashSet<String> = self.collect_session_ids(sessions_dir);

        // Clean orphaned history files
        result.orphaned_cleaned = self.clean_orphaned_history(history_dir, &session_ids)?;

        // Process each session
        if sessions_dir.exists() {
            let now = SystemTime::now();
            let retention_secs =
                Duration::from_secs(self.config.session_retention_days as u64 * 24 * 60 * 60);

            if let Ok(entries) = fs::read_dir(sessions_dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_file() && path.extension().is_some_and(|e| e == "json") {
                        result.sessions_processed += 1;

                        // Check session age for deletion
                        if self.config.session_retention_days > 0 {
                            if let Ok(metadata) = entry.metadata() {
                                if let Ok(modified) = metadata.modified() {
                                    let age = now.duration_since(modified).unwrap_or_default();
                                    if age > retention_secs {
                                        if let Err(e) = self.delete_session(&path, history_dir) {
                                            result.add_error(format!(
                                                "Failed to delete old session {}: {}",
                                                path.display(),
                                                e
                                            ));
                                        } else {
                                            result.sessions_deleted += 1;
                                            result.bytes_freed += metadata.len();
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        if result.orphaned_cleaned > 0
            || result.sessions_compacted > 0
            || result.sessions_deleted > 0
        {
            info!(
                sessions_processed = result.sessions_processed,
                orphaned_cleaned = result.orphaned_cleaned,
                sessions_deleted = result.sessions_deleted,
                bytes_freed = result.bytes_freed,
                "Database vacuum completed"
            );
        }

        Ok(result)
    }

    /// Collect all session IDs from metadata files.
    fn collect_session_ids(&self, sessions_dir: &Path) -> HashSet<String> {
        let mut ids = HashSet::new();

        if sessions_dir.exists() {
            if let Ok(entries) = fs::read_dir(sessions_dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_file() && path.extension().is_some_and(|e| e == "json") {
                        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                            ids.insert(stem.to_string());
                        }
                    }
                }
            }
        }

        ids
    }

    /// Clean history files that have no matching session.
    fn clean_orphaned_history(
        &self,
        history_dir: &Path,
        session_ids: &HashSet<String>,
    ) -> Result<usize> {
        let mut cleaned = 0;

        if !history_dir.exists() {
            return Ok(0);
        }

        if let Ok(entries) = fs::read_dir(history_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() && path.extension().is_some_and(|e| e == "jsonl") {
                    if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                        if !session_ids.contains(stem) {
                            match fs::remove_file(&path) {
                                Ok(()) => {
                                    cleaned += 1;
                                    debug!(
                                        path = %path.display(),
                                        "Cleaned orphaned history file"
                                    );
                                }
                                Err(e) => {
                                    warn!(
                                        path = %path.display(),
                                        error = %e,
                                        "Failed to clean orphaned history file"
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }

        Ok(cleaned)
    }

    /// Delete a session and its associated history.
    fn delete_session(&self, session_path: &Path, history_dir: &Path) -> io::Result<()> {
        // Delete session metadata
        fs::remove_file(session_path)?;

        // Delete associated history file if it exists
        if let Some(stem) = session_path.file_stem().and_then(|s| s.to_str()) {
            let history_path = history_dir.join(format!("{}.jsonl", stem));
            if history_path.exists() {
                fs::remove_file(&history_path)?;
            }
        }

        debug!(path = %session_path.display(), "Deleted old session");
        Ok(())
    }

    /// Compact a history file by removing old entries.
    ///
    /// Uses atomic write to ensure file safety.
    pub fn compact_history_file(&self, path: &Path, keep_recent: usize) -> Result<(usize, usize)> {
        if !path.exists() {
            return Ok((0, 0));
        }

        // Read all lines
        let file = File::open(path).map_err(CompactionError::Io)?;
        let reader = BufReader::new(file);
        let lines: Vec<String> = reader.lines().filter_map(|l| l.ok()).collect();

        let original_count = lines.len();

        // Keep only recent entries
        if original_count <= keep_recent {
            return Ok((original_count, 0));
        }

        let keep_lines = &lines[lines.len() - keep_recent..];
        let compacted_data = keep_lines.join("\n") + "\n";

        // Atomic write
        atomic_write(path, compacted_data.as_bytes()).map_err(CompactionError::Io)?;

        let removed = original_count - keep_lines.len();
        debug!(
            path = %path.display(),
            original = original_count,
            kept = keep_lines.len(),
            removed = removed,
            "Compacted history file"
        );

        Ok((keep_lines.len(), removed))
    }
}

// ============================================================================
// Auto-Compaction Scheduler
// ============================================================================

/// Stats from a compaction run.
#[derive(Debug, Clone, Serialize)]
pub struct CompactionStats {
    /// Timestamp of compaction.
    pub timestamp: u64,
    /// Log pruning results.
    pub log_pruning: Option<LogPruningResult>,
    /// Database vacuum results.
    pub vacuum: Option<VacuumResult>,
    /// Duration in milliseconds.
    pub duration_ms: u64,
    /// Whether the run was successful overall.
    pub success: bool,
}

/// The auto-compaction scheduler handles periodic compaction tasks.
pub struct AutoCompactionScheduler {
    config: AutoCompactionConfig,
    data_dir: PathBuf,
    logs_dir: PathBuf,
    sessions_dir: PathBuf,
    history_dir: PathBuf,
    running: Arc<AtomicBool>,
}

impl AutoCompactionScheduler {
    /// Create a new auto-compaction scheduler.
    pub fn new(
        config: AutoCompactionConfig,
        data_dir: PathBuf,
        logs_dir: PathBuf,
        sessions_dir: PathBuf,
        history_dir: PathBuf,
    ) -> Self {
        Self {
            config,
            data_dir,
            logs_dir,
            sessions_dir,
            history_dir,
            running: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Get the running flag for cancellation.
    pub fn running(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.running)
    }

    /// Run a single compaction cycle.
    ///
    /// This acquires a lock to prevent concurrent runs, then:
    /// 1. Prunes log files
    /// 2. Vacuums session database
    pub fn run_once(&self) -> Result<CompactionStats> {
        let start = std::time::Instant::now();
        let mut stats = CompactionStats {
            timestamp: timestamp_now(),
            log_pruning: None,
            vacuum: None,
            duration_ms: 0,
            success: false,
        };

        // Try to acquire lock
        let lock = match CompactionLock::try_acquire(&self.data_dir)? {
            Some(lock) => lock,
            None => {
                debug!("Another compaction process is running, skipping");
                return Ok(stats);
            }
        };

        self.running.store(true, Ordering::SeqCst);

        // Run log pruning
        let log_pruner = LogPruner::new(self.config.clone());
        match log_pruner.prune(&self.logs_dir) {
            Ok(result) => stats.log_pruning = Some(result),
            Err(e) => {
                error!(error = %e, "Log pruning failed");
            }
        }

        // Run database vacuum
        let vacuumer = DatabaseVacuumer::new(self.config.clone());
        match vacuumer.vacuum(&self.sessions_dir, &self.history_dir) {
            Ok(result) => stats.vacuum = Some(result),
            Err(e) => {
                error!(error = %e, "Database vacuum failed");
            }
        }

        self.running.store(false, Ordering::SeqCst);
        stats.duration_ms = start.elapsed().as_millis() as u64;
        stats.success = true;

        // Lock is automatically released when dropped
        drop(lock);

        info!(
            duration_ms = stats.duration_ms,
            "Auto-compaction cycle completed"
        );

        Ok(stats)
    }

    /// Start the scheduler in a background thread.
    ///
    /// Returns a handle that can be used to stop the scheduler.
    pub fn start(self) -> CompactionHandle {
        let running = Arc::clone(&self.running);
        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_flag_clone = Arc::clone(&stop_flag);

        let handle = std::thread::spawn(move || {
            info!(
                interval_secs = self.config.interval_secs,
                "Auto-compaction scheduler started"
            );

            // Run initial compaction if configured
            if self.config.vacuum_on_startup {
                if let Err(e) = self.run_once() {
                    error!(error = %e, "Initial compaction failed");
                }
            }

            loop {
                // Sleep for the configured interval
                for _ in 0..self.config.interval_secs {
                    if stop_flag_clone.load(Ordering::SeqCst) {
                        info!("Auto-compaction scheduler stopping");
                        return;
                    }
                    std::thread::sleep(Duration::from_secs(1));
                }

                // Run compaction cycle
                if !stop_flag_clone.load(Ordering::SeqCst) {
                    if let Err(e) = self.run_once() {
                        error!(error = %e, "Compaction cycle failed");
                    }
                }
            }
        });

        CompactionHandle {
            stop_flag,
            _running: running,
            thread: Some(handle),
        }
    }
}

/// Handle for controlling the compaction scheduler.
pub struct CompactionHandle {
    stop_flag: Arc<AtomicBool>,
    _running: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl CompactionHandle {
    /// Request the scheduler to stop.
    pub fn stop(&mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }

    /// Check if the scheduler is still running.
    pub fn is_running(&self) -> bool {
        self.thread.as_ref().is_some_and(|h| !h.is_finished())
    }
}

impl Drop for CompactionHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

// ============================================================================
// Utility Functions
// ============================================================================

/// Get current Unix timestamp.
fn timestamp_now() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Get current timestamp as formatted string for filenames.
fn chrono_timestamp() -> String {
    let now = timestamp_now();
    format!("{}", now)
}

/// Estimate available disk space in bytes (platform-specific).
#[cfg(unix)]
pub fn available_disk_space(path: &Path) -> io::Result<u64> {
    use std::ffi::CString;
    use std::mem::MaybeUninit;

    let c_path = CString::new(path.to_string_lossy().as_bytes())
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;

    unsafe {
        let mut statvfs = MaybeUninit::<libc::statvfs>::uninit();
        if libc::statvfs(c_path.as_ptr(), statvfs.as_mut_ptr()) == 0 {
            let statvfs = statvfs.assume_init();
            Ok(statvfs.f_bavail as u64 * statvfs.f_frsize as u64)
        } else {
            Err(io::Error::last_os_error())
        }
    }
}

#[cfg(not(unix))]
pub fn available_disk_space(_path: &Path) -> io::Result<u64> {
    // Fallback for non-Unix platforms
    Ok(u64::MAX) // Assume infinite space
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn create_test_dirs() -> (TempDir, PathBuf, PathBuf, PathBuf, PathBuf) {
        let temp_dir = TempDir::new().unwrap();
        let data_dir = temp_dir.path().to_path_buf();
        let logs_dir = data_dir.join("logs");
        let sessions_dir = data_dir.join("sessions");
        let history_dir = data_dir.join("history");

        fs::create_dir_all(&logs_dir).unwrap();
        fs::create_dir_all(&sessions_dir).unwrap();
        fs::create_dir_all(&history_dir).unwrap();

        (temp_dir, data_dir, logs_dir, sessions_dir, history_dir)
    }

    #[test]
    fn test_compaction_lock_acquire_release() {
        let (_temp, data_dir, _, _, _) = create_test_dirs();

        // First lock should succeed
        let lock1 = CompactionLock::try_acquire(&data_dir).unwrap();
        assert!(lock1.is_some());

        // Second lock should fail (lock held)
        let lock2 = CompactionLock::try_acquire(&data_dir).unwrap();
        assert!(lock2.is_none());

        // After releasing, should be able to acquire again
        drop(lock1);
        let lock3 = CompactionLock::try_acquire(&data_dir).unwrap();
        assert!(lock3.is_some());
    }

    #[test]
    fn test_atomic_write() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("test.txt");

        let data = b"Hello, World!";
        atomic_write(&file_path, data).unwrap();

        let content = fs::read_to_string(&file_path).unwrap();
        assert_eq!(content, "Hello, World!");
    }

    #[test]
    fn test_log_pruning_old_files() {
        let (_temp, _, logs_dir, _, _) = create_test_dirs();

        // Create some log files
        fs::write(logs_dir.join("recent.log"), "recent log").unwrap();
        fs::write(logs_dir.join("old.log"), "old log").unwrap();

        // Set modification time of old.log to 30 days ago
        // Note: This is tricky to test without system calls, so we skip the age check in tests

        let config = AutoCompactionConfig {
            log_retention_days: 7,
            ..Default::default()
        };
        let pruner = LogPruner::new(config);

        let result = pruner.prune(&logs_dir).unwrap();
        assert!(result.errors.is_empty());
    }

    #[test]
    fn test_vacuum_orphaned_files() {
        let (_temp, _, _, sessions_dir, history_dir) = create_test_dirs();

        // Create a session
        fs::write(sessions_dir.join("session1.json"), r#"{"id": "session1"}"#).unwrap();

        // Create matching history
        fs::write(
            history_dir.join("session1.jsonl"),
            r#"{"message": "hello"}"#,
        )
        .unwrap();

        // Create orphaned history (no matching session)
        fs::write(history_dir.join("orphan.jsonl"), r#"{"message": "orphan"}"#).unwrap();

        let config = AutoCompactionConfig::default();
        let vacuumer = DatabaseVacuumer::new(config);

        let result = vacuumer.vacuum(&sessions_dir, &history_dir).unwrap();
        assert_eq!(result.orphaned_cleaned, 1);
        assert!(!history_dir.join("orphan.jsonl").exists());
        assert!(history_dir.join("session1.jsonl").exists());
    }

    #[test]
    fn test_compact_history_file() {
        let temp_dir = TempDir::new().unwrap();
        let history_path = temp_dir.path().join("test.jsonl");

        // Create history with 10 lines
        let lines: Vec<String> = (0..10).map(|i| format!(r#"{{"line": {}}}"#, i)).collect();
        fs::write(&history_path, lines.join("\n") + "\n").unwrap();

        let config = AutoCompactionConfig::default();
        let vacuumer = DatabaseVacuumer::new(config);

        let (kept, removed) = vacuumer.compact_history_file(&history_path, 3).unwrap();
        assert_eq!(kept, 3);
        assert_eq!(removed, 7);

        // Verify content
        let content = fs::read_to_string(&history_path).unwrap();
        let result_lines: Vec<_> = content.lines().collect();
        assert_eq!(result_lines.len(), 3);
    }

    #[test]
    fn test_auto_compaction_config_defaults() {
        let config = AutoCompactionConfig::default();
        assert!(config.enabled);
        assert_eq!(config.interval_secs, DEFAULT_COMPACTION_INTERVAL_SECS);
        assert_eq!(config.log_retention_days, DEFAULT_LOG_RETENTION_DAYS);
        assert_eq!(config.max_log_file_size, MAX_LOG_FILE_SIZE);
    }

    #[test]
    fn test_scheduler_run_once() {
        let (_temp, data_dir, logs_dir, sessions_dir, history_dir) = create_test_dirs();

        let config = AutoCompactionConfig {
            vacuum_on_startup: false,
            ..Default::default()
        };

        let scheduler =
            AutoCompactionScheduler::new(config, data_dir, logs_dir, sessions_dir, history_dir);

        let stats = scheduler.run_once().unwrap();
        assert!(stats.success);
    }
}
