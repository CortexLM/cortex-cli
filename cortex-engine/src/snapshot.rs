//! Snapshot service for tracking file system changes.

use crate::diff::UnifiedDiff;
use crate::error::Result;
use cortex_snapshot::{DEFAULT_MAX_SNAPSHOTS, Snapshot, SnapshotManager, SnapshotStorage};
use std::path::PathBuf;
use tracing::{debug, info, warn};

/// Service for managing snapshots during agent turns.
pub struct SnapshotService {
    manager: SnapshotManager,
    storage: SnapshotStorage,
    before_snapshot: Option<Snapshot>,
    after_snapshot: Option<Snapshot>,
    target_files: Vec<PathBuf>,
    /// Counter for cleanup frequency (cleanup every N operations).
    operation_count: usize,
}

/// Cleanup frequency: run cleanup every N snapshot operations.
const CLEANUP_FREQUENCY: usize = 10;

impl SnapshotService {
    /// Create a new snapshot service.
    pub fn new(workspace_root: impl Into<PathBuf>, data_dir: impl Into<PathBuf>) -> Self {
        let data_dir = data_dir.into();
        Self {
            manager: SnapshotManager::new(workspace_root, &data_dir),
            storage: SnapshotStorage::new(&data_dir),
            before_snapshot: None,
            after_snapshot: None,
            target_files: Vec::new(),
            operation_count: 0,
        }
    }

    /// Set target files for the next snapshots.
    pub fn set_target_files(&mut self, files: Vec<PathBuf>) {
        self.target_files = files;
    }

    /// Clear target files.
    pub fn clear_target_files(&mut self) {
        self.target_files.clear();
    }

    /// Take a 'before' snapshot.
    pub async fn take_before(&mut self) -> Result<()> {
        info!("Taking 'before' snapshot");

        // Periodic cleanup to prevent accumulation
        self.maybe_cleanup().await;

        let snapshot = self
            .manager
            .create()
            .await
            .map_err(|e| crate::error::CortexError::Internal(e.to_string()))?;
        self.before_snapshot = Some(snapshot);
        Ok(())
    }

    /// Take an 'after' snapshot.
    pub async fn take_after(&mut self) -> Result<()> {
        info!("Taking 'after' snapshot");
        let snapshot = self
            .manager
            .create()
            .await
            .map_err(|e| crate::error::CortexError::Internal(e.to_string()))?;
        self.after_snapshot = Some(snapshot);
        Ok(())
    }

    /// Detect changes between 'before' and 'after' snapshots.
    pub async fn detect_changes(&mut self) -> Result<UnifiedDiff> {
        let before = self.before_snapshot.as_ref().ok_or_else(|| {
            crate::error::CortexError::Internal("No 'before' snapshot taken".to_string())
        })?;

        let after = self.after_snapshot.as_ref().ok_or_else(|| {
            crate::error::CortexError::Internal("No 'after' snapshot taken".to_string())
        })?;

        if before.tree_hash == after.tree_hash {
            debug!("No changes detected between snapshots");
            return Ok(UnifiedDiff::empty());
        }

        let files = if self.target_files.is_empty() {
            None
        } else {
            Some(&self.target_files[..])
        };

        let diff_text = self
            .manager
            .diff_between_filtered(before, after, files)
            .await
            .map_err(|e| crate::error::CortexError::Internal(e.to_string()))?;

        if diff_text.is_empty() {
            return Ok(UnifiedDiff::empty());
        }

        UnifiedDiff::parse(&diff_text)
    }

    /// Get the 'before' snapshot.
    pub fn before_snapshot(&self) -> Option<&Snapshot> {
        self.before_snapshot.as_ref()
    }

    /// Get the 'after' snapshot.
    pub fn after_snapshot(&self) -> Option<&Snapshot> {
        self.after_snapshot.as_ref()
    }

    /// Reset the service state.
    /// Also triggers cleanup of old snapshots to prevent accumulation.
    pub fn reset(&mut self) {
        self.before_snapshot = None;
        self.after_snapshot = None;
        self.target_files.clear();
    }

    /// Reset the service state with async cleanup.
    /// This should be called when an error occurs to ensure orphaned snapshots are cleaned up.
    pub async fn reset_with_cleanup(&mut self) {
        self.before_snapshot = None;
        self.after_snapshot = None;
        self.target_files.clear();

        // Force cleanup on error/reset
        if let Err(e) = self.cleanup().await {
            warn!("Failed to cleanup snapshots on reset: {}", e);
        }
    }

    /// Perform periodic cleanup if the operation count threshold is reached.
    async fn maybe_cleanup(&mut self) {
        self.operation_count += 1;
        if self.operation_count >= CLEANUP_FREQUENCY {
            self.operation_count = 0;
            if let Err(e) = self.cleanup().await {
                warn!("Periodic snapshot cleanup failed: {}", e);
            }
        }
    }

    /// Clean up old snapshots to prevent accumulation.
    pub async fn cleanup(&self) -> Result<()> {
        debug!("Running snapshot cleanup");
        let _removed = self
            .storage
            .cleanup_old_snapshots(Some(DEFAULT_MAX_SNAPSHOTS), None)
            .await
            .map_err(|e: cortex_snapshot::SnapshotError| {
                crate::error::CortexError::Internal(e.to_string())
            })?;
        Ok(())
    }

    /// Clean up old snapshots with custom limits.
    pub async fn cleanup_with_limits(
        &self,
        max_count: Option<usize>,
        max_age_secs: Option<i64>,
    ) -> Result<()> {
        debug!("Running snapshot cleanup with custom limits");
        let _removed = self
            .storage
            .cleanup_old_snapshots(max_count, max_age_secs)
            .await
            .map_err(|e: cortex_snapshot::SnapshotError| {
                crate::error::CortexError::Internal(e.to_string())
            })?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[tokio::test]
    async fn test_snapshot_service() {
        let temp_dir = TempDir::new().unwrap();
        let data_dir = TempDir::new().unwrap();

        // Initialize git in temp_dir because SnapshotManager uses it
        let _ = tokio::process::Command::new("git")
            .arg("init")
            .current_dir(temp_dir.path())
            .output()
            .await
            .unwrap();

        let mut service = SnapshotService::new(temp_dir.path(), data_dir.path());

        // Create a file
        let file_path = temp_dir.path().join("test.txt");
        tokio::fs::write(&file_path, "original content")
            .await
            .unwrap();

        // Take before
        service.take_before().await.unwrap();

        // Modify file
        tokio::fs::write(&file_path, "modified content")
            .await
            .unwrap();

        // Take after
        service.take_after().await.unwrap();

        // Detect changes
        let diff = service.detect_changes().await.unwrap();
        assert!(!diff.is_empty());
        assert_eq!(diff.file_count(), 1);

        let file_diff = &diff.files[0];
        assert!(file_diff.to_string().contains("-original content"));
        assert!(file_diff.to_string().contains("+modified content"));
    }
}
