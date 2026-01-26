//! Cleanup command implementation.
//!
//! The `cleanup` command removes old temporary files created by Cortex,
//! helping users manage disk space by cleaning up accumulated temp files.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use thiserror::Error;

/// Default age threshold for temp file cleanup (7 days).
pub const DEFAULT_MAX_AGE_DAYS: u64 = 7;

/// Errors that can occur during cleanup command execution.
#[derive(Debug, Error)]
pub enum CleanupError {
    /// Failed to read directory.
    #[error("Failed to read directory '{path}': {source}")]
    ReadDir {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    /// Failed to get file metadata.
    #[error("Failed to get metadata for '{path}': {source}")]
    Metadata {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    /// Failed to remove file.
    #[error("Failed to remove file '{path}': {source}")]
    RemoveFile {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    /// Failed to remove directory.
    #[error("Failed to remove directory '{path}': {source}")]
    RemoveDir {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

/// Result of executing the cleanup command.
#[derive(Debug, Clone, Default)]
pub struct CleanupResult {
    /// Number of files removed.
    pub files_removed: usize,
    /// Number of directories removed.
    pub dirs_removed: usize,
    /// Total bytes freed.
    pub bytes_freed: u64,
    /// Files that were skipped (e.g., in use or too new).
    pub files_skipped: usize,
    /// Errors encountered during cleanup (non-fatal).
    pub errors: Vec<String>,
}

impl CleanupResult {
    /// Get a user-friendly message describing the result.
    pub fn message(&self) -> String {
        if self.files_removed == 0 && self.dirs_removed == 0 {
            "No temporary files found to clean up.".to_string()
        } else {
            let bytes_str = format_bytes(self.bytes_freed);
            let mut msg = format!(
                "Cleaned up {} file(s) and {} directory(ies), freeing {}.",
                self.files_removed, self.dirs_removed, bytes_str
            );
            if self.files_skipped > 0 {
                msg.push_str(&format!(
                    " Skipped {} file(s) (too new or in use).",
                    self.files_skipped
                ));
            }
            if !self.errors.is_empty() {
                msg.push_str(&format!(" Encountered {} error(s).", self.errors.len()));
            }
            msg
        }
    }

    /// Check if cleanup was successful (no fatal errors).
    pub fn is_success(&self) -> bool {
        self.errors.len() < 10 // Allow some non-fatal errors
    }
}

/// Format bytes as human-readable string.
fn format_bytes(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;

    if bytes >= GB {
        format!("{:.2} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.2} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.2} KB", bytes as f64 / KB as f64)
    } else {
        format!("{} bytes", bytes)
    }
}

/// Options for the cleanup command.
#[derive(Debug, Clone)]
pub struct CleanupOptions {
    /// Maximum age in days for files to keep (files older than this will be removed).
    pub max_age_days: u64,
    /// If true, only show what would be removed without actually removing.
    pub dry_run: bool,
    /// If true, show verbose output.
    pub verbose: bool,
    /// Additional directories to clean (besides the default Cortex temp dir).
    pub additional_dirs: Vec<PathBuf>,
}

impl Default for CleanupOptions {
    fn default() -> Self {
        Self {
            max_age_days: DEFAULT_MAX_AGE_DAYS,
            dry_run: false,
            verbose: false,
            additional_dirs: Vec::new(),
        }
    }
}

/// The cleanup command handler.
#[derive(Debug, Clone, Default)]
pub struct CleanupCommand {
    options: CleanupOptions,
}

impl CleanupCommand {
    /// Create a new cleanup command handler with default options.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create with custom options.
    pub fn with_options(options: CleanupOptions) -> Self {
        Self { options }
    }

    /// Set the maximum age in days.
    pub fn max_age_days(mut self, days: u64) -> Self {
        self.options.max_age_days = days;
        self
    }

    /// Set dry run mode.
    pub fn dry_run(mut self, dry_run: bool) -> Self {
        self.options.dry_run = dry_run;
        self
    }

    /// Set verbose mode.
    pub fn verbose(mut self, verbose: bool) -> Self {
        self.options.verbose = verbose;
        self
    }

    /// Execute the cleanup command.
    pub fn execute(&self) -> CleanupResult {
        let mut result = CleanupResult::default();
        let max_age = Duration::from_secs(self.options.max_age_days * 24 * 60 * 60);
        let now = SystemTime::now();

        // Get the Cortex temp directory
        let cortex_temp_dir = get_cortex_temp_dir();

        // Also check the system temp directory for Cortex-related files
        let system_temp_dir = get_system_temp_dir();

        // Clean Cortex temp directory
        if cortex_temp_dir.exists() {
            self.clean_directory(&cortex_temp_dir, max_age, now, &mut result, true);
        }

        // Clean Cortex-related files from system temp directory
        // (files matching patterns like fabric-patch-*.diff, fabric_screenshot_*.png)
        if system_temp_dir.exists() {
            self.clean_cortex_files_in_dir(&system_temp_dir, max_age, now, &mut result);
        }

        // Clean additional directories if specified
        for dir in &self.options.additional_dirs {
            if dir.exists() {
                self.clean_directory(dir, max_age, now, &mut result, true);
            }
        }

        result
    }

    /// Execute the cleanup command asynchronously.
    pub async fn execute_async(&self) -> CleanupResult {
        // For now, delegate to sync version wrapped in spawn_blocking
        // This could be made fully async with tokio::fs in the future
        let options = self.options.clone();
        tokio::task::spawn_blocking(move || CleanupCommand::with_options(options).execute())
            .await
            .unwrap_or_default()
    }

    /// Clean all files and subdirectories in a directory.
    fn clean_directory(
        &self,
        dir: &Path,
        max_age: Duration,
        now: SystemTime,
        result: &mut CleanupResult,
        remove_empty_dir: bool,
    ) {
        let entries = match std::fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(e) => {
                result
                    .errors
                    .push(format!("Failed to read {}: {}", dir.display(), e));
                return;
            }
        };

        for entry in entries.flatten() {
            let path = entry.path();

            if path.is_dir() {
                // Recursively clean subdirectories
                self.clean_directory(&path, max_age, now, result, true);
            } else if path.is_file() {
                self.try_remove_file(&path, max_age, now, result);
            }
        }

        // Remove the directory if it's now empty and we should remove it
        if remove_empty_dir
            && let Ok(mut entries) = std::fs::read_dir(dir)
                && entries.next().is_none() {
                    // Directory is empty
                    if self.options.dry_run {
                        if self.options.verbose {
                            println!("[dry-run] Would remove empty directory: {}", dir.display());
                        }
                        result.dirs_removed += 1;
                    } else if let Err(e) = std::fs::remove_dir(dir) {
                        result.errors.push(format!(
                            "Failed to remove directory {}: {}",
                            dir.display(),
                            e
                        ));
                    } else {
                        if self.options.verbose {
                            println!("Removed empty directory: {}", dir.display());
                        }
                        result.dirs_removed += 1;
                    }
                }
    }

    /// Clean only Cortex-related files in a directory (not recursive).
    fn clean_cortex_files_in_dir(
        &self,
        dir: &Path,
        max_age: Duration,
        now: SystemTime,
        result: &mut CleanupResult,
    ) {
        let entries = match std::fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(e) => {
                result
                    .errors
                    .push(format!("Failed to read {}: {}", dir.display(), e));
                return;
            }
        };

        for entry in entries.flatten() {
            let path = entry.path();

            if path.is_file() {
                // Check if this is a Cortex-related temp file
                if let Some(filename) = path.file_name().and_then(|f| f.to_str())
                    && is_cortex_temp_file(filename) {
                        self.try_remove_file(&path, max_age, now, result);
                    }
            }
        }
    }

    /// Try to remove a file if it's old enough.
    fn try_remove_file(
        &self,
        path: &Path,
        max_age: Duration,
        now: SystemTime,
        result: &mut CleanupResult,
    ) {
        let metadata = match std::fs::metadata(path) {
            Ok(m) => m,
            Err(e) => {
                result.errors.push(format!(
                    "Failed to get metadata for {}: {}",
                    path.display(),
                    e
                ));
                return;
            }
        };

        let modified = match metadata.modified() {
            Ok(m) => m,
            Err(e) => {
                result.errors.push(format!(
                    "Failed to get modification time for {}: {}",
                    path.display(),
                    e
                ));
                return;
            }
        };

        // Check if file is old enough to remove
        let age = now.duration_since(modified).unwrap_or(Duration::ZERO);
        if age < max_age {
            result.files_skipped += 1;
            if self.options.verbose {
                println!("Skipping (too new): {}", path.display());
            }
            return;
        }

        let file_size = metadata.len();

        if self.options.dry_run {
            if self.options.verbose {
                println!(
                    "[dry-run] Would remove: {} ({})",
                    path.display(),
                    format_bytes(file_size)
                );
            }
            result.files_removed += 1;
            result.bytes_freed += file_size;
        } else {
            match std::fs::remove_file(path) {
                Ok(()) => {
                    if self.options.verbose {
                        println!("Removed: {} ({})", path.display(), format_bytes(file_size));
                    }
                    result.files_removed += 1;
                    result.bytes_freed += file_size;
                }
                Err(e) => {
                    result
                        .errors
                        .push(format!("Failed to remove {}: {}", path.display(), e));
                }
            }
        }
    }
}

/// Check if a filename matches known Cortex temp file patterns.
fn is_cortex_temp_file(filename: &str) -> bool {
    // Patterns used by Cortex for temp files
    filename.starts_with("fabric-patch-") && filename.ends_with(".diff")
        || filename.starts_with("fabric_screenshot_") && filename.ends_with(".png")
        || filename.starts_with("cortex-patch-") && filename.ends_with(".diff")
        || filename.starts_with("cortex_screenshot_") && filename.ends_with(".png")
        || filename.starts_with("cortex-")
            && (filename.ends_with(".tmp") || filename.ends_with(".temp"))
}

/// Get the Cortex-specific temp directory.
fn get_cortex_temp_dir() -> PathBuf {
    let base_temp = get_system_temp_dir();
    #[cfg(target_os = "windows")]
    {
        base_temp.join("Cortex")
    }
    #[cfg(not(target_os = "windows"))]
    {
        base_temp.join("cortex")
    }
}

/// Get the system temp directory.
fn get_system_temp_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("TEMP")
            .or_else(|| std::env::var_os("TMP"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("C:\\Windows\\Temp"))
    }

    #[cfg(not(target_os = "windows"))]
    {
        std::env::var_os("TMPDIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/tmp"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn test_cleanup_result_message_empty() {
        let result = CleanupResult::default();
        assert!(result.message().contains("No temporary files"));
    }

    #[test]
    fn test_cleanup_result_message_with_files() {
        let result = CleanupResult {
            files_removed: 5,
            dirs_removed: 2,
            bytes_freed: 1024 * 1024, // 1 MB
            files_skipped: 1,
            errors: Vec::new(),
        };
        let msg = result.message();
        assert!(msg.contains("5 file(s)"));
        assert!(msg.contains("2 directory(ies)"));
        assert!(msg.contains("MB"));
        assert!(msg.contains("1 file(s) (too new"));
    }

    #[test]
    fn test_format_bytes() {
        assert_eq!(format_bytes(0), "0 bytes");
        assert_eq!(format_bytes(512), "512 bytes");
        assert_eq!(format_bytes(1024), "1.00 KB");
        assert_eq!(format_bytes(1024 * 1024), "1.00 MB");
        assert_eq!(format_bytes(1024 * 1024 * 1024), "1.00 GB");
    }

    #[test]
    fn test_is_cortex_temp_file() {
        assert!(is_cortex_temp_file("fabric-patch-12345.diff"));
        assert!(is_cortex_temp_file("fabric_screenshot_123.png"));
        assert!(is_cortex_temp_file("cortex-patch-abc.diff"));
        assert!(is_cortex_temp_file("cortex-temp.tmp"));
        assert!(!is_cortex_temp_file("random-file.txt"));
        assert!(!is_cortex_temp_file("not-cortex.diff"));
    }

    #[test]
    fn test_cleanup_dry_run() {
        let temp_dir = TempDir::new().unwrap();

        // Create some test files
        let old_file = temp_dir.path().join("old-file.tmp");
        fs::write(&old_file, "test content").unwrap();

        // Set the modification time to be old (manually not possible easily, so we test dry run behavior)
        let cmd = CleanupCommand::new().dry_run(true).max_age_days(0); // 0 days means all files are "old"

        // Execute with a custom directory
        let options = CleanupOptions {
            max_age_days: 0,
            dry_run: true,
            verbose: false,
            additional_dirs: vec![temp_dir.path().to_path_buf()],
        };
        let cmd = CleanupCommand::with_options(options);
        let result = cmd.execute();

        // File should still exist (dry run)
        assert!(old_file.exists());
        // Should report it would be removed
        assert!(result.files_removed > 0 || result.files_skipped > 0);
    }

    #[test]
    fn test_cleanup_actual_removal() {
        let temp_dir = TempDir::new().unwrap();

        // Create a test file
        let test_file = temp_dir.path().join("test-file.tmp");
        fs::write(&test_file, "test content").unwrap();

        // Execute cleanup with 0 day max age (all files are old)
        let options = CleanupOptions {
            max_age_days: 0,
            dry_run: false,
            verbose: false,
            additional_dirs: vec![temp_dir.path().to_path_buf()],
        };
        let cmd = CleanupCommand::with_options(options);
        let result = cmd.execute();

        // File should be removed
        assert!(!test_file.exists());
        assert!(result.files_removed > 0);
    }

    #[test]
    fn test_cleanup_options_default() {
        let options = CleanupOptions::default();
        assert_eq!(options.max_age_days, DEFAULT_MAX_AGE_DAYS);
        assert!(!options.dry_run);
        assert!(!options.verbose);
    }
}
