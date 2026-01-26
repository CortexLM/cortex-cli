//! Turn Diff Tracker - Tracks file changes during a conversation turn.
//!
//! This module provides functionality to:
//! - Snapshot files at the beginning of a turn
//! - Track changes (create, modify, delete, rename) during the turn
//! - Generate unified diffs compatible with Git
//! - Handle binary files and symlinks
//!
//! Based on the Codex implementation with adaptations for Cortex.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use sha1::{Digest, Sha1};

const ZERO_OID: &str = "0000000000000000000000000000000000000000";
const DEV_NULL: &str = "/dev/null";

/// A snapshot of a file's content at a point in time.
#[derive(Debug, Clone)]
pub struct FileSnapshot {
    /// The file content as bytes.
    pub content: Vec<u8>,
    /// Whether the file is binary (non-UTF8).
    pub is_binary: bool,
}

impl FileSnapshot {
    /// Create a new file snapshot from content.
    pub fn new(content: Vec<u8>) -> Self {
        let is_binary = std::str::from_utf8(&content).is_err();
        Self { content, is_binary }
    }

    /// Create an empty snapshot.
    pub fn empty() -> Self {
        Self {
            content: Vec::new(),
            is_binary: false,
        }
    }
}

/// Represents a change to a file.
#[derive(Debug, Clone)]
pub struct FileChange {
    /// The path of the file.
    pub path: PathBuf,
    /// The type of change.
    pub change_type: ChangeType,
    /// The unified diff (if available for text files).
    pub diff: Option<String>,
}

/// The type of change made to a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChangeType {
    /// File was created.
    Created,
    /// File was modified.
    Modified,
    /// File was deleted.
    Deleted,
    /// File was renamed from another path.
    Renamed { from: PathBuf },
}

/// Internal information about a baseline file.
#[derive(Debug)]
struct BaselineFileInfo {
    /// Original path of the file.
    path: PathBuf,
    /// Content at baseline.
    content: Vec<u8>,
    /// File mode at baseline.
    mode: FileMode,
    /// Git object ID at baseline.
    oid: String,
}

/// File mode for Git diff output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FileMode {
    /// Regular file (644).
    Regular,
    /// Executable file (755) - Unix only.
    #[cfg(unix)]
    Executable,
    /// Symbolic link (120000).
    Symlink,
}

impl FileMode {
    fn as_str(self) -> &'static str {
        match self {
            FileMode::Regular => "100644",
            #[cfg(unix)]
            FileMode::Executable => "100755",
            FileMode::Symlink => "120000",
        }
    }
}

impl std::fmt::Display for FileMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Tracks file changes during a conversation turn.
///
/// # Example
///
/// ```no_run
/// use cortex_engine::turn_diff_tracker::TurnDiffTracker;
/// use std::path::Path;
///
/// let mut tracker = TurnDiffTracker::new("turn-123".to_string());
///
/// // Snapshot a file before modification
/// tracker.snapshot_file(Path::new("src/main.rs")).ok();
///
/// // ... file gets modified ...
///
/// // Get the diff
/// if let Ok(Some(diff)) = tracker.generate_diff(Path::new("src/main.rs")) {
///     println!("Changes:\n{}", diff);
/// }
/// ```
#[derive(Debug, Default)]
pub struct TurnDiffTracker {
    /// Unique identifier for this turn.
    turn_id: String,
    /// Map from external path to internal identifier.
    external_to_internal: HashMap<PathBuf, String>,
    /// Internal identifier to baseline file info.
    baseline_info: HashMap<String, BaselineFileInfo>,
    /// Internal identifier to current path (for rename tracking).
    internal_to_current: HashMap<String, PathBuf>,
    /// Cache of git worktree roots.
    git_root_cache: Vec<PathBuf>,
}

impl TurnDiffTracker {
    /// Create a new turn diff tracker.
    pub fn new(turn_id: String) -> Self {
        Self {
            turn_id,
            external_to_internal: HashMap::new(),
            baseline_info: HashMap::new(),
            internal_to_current: HashMap::new(),
            git_root_cache: Vec::new(),
        }
    }

    /// Get the turn ID.
    pub fn turn_id(&self) -> &str {
        &self.turn_id
    }

    /// Snapshot a single file.
    ///
    /// This captures the file's current state as the baseline for diff computation.
    /// If the file doesn't exist, an empty baseline is created (for tracking new files).
    pub fn snapshot_file(&mut self, path: &Path) -> io::Result<()> {
        let canonical = self.canonicalize_path(path);

        // Already have a baseline for this path
        if self.external_to_internal.contains_key(&canonical) {
            return Ok(());
        }

        let internal = uuid::Uuid::new_v4().to_string();
        self.external_to_internal
            .insert(canonical.clone(), internal.clone());
        self.internal_to_current
            .insert(internal.clone(), canonical.clone());

        let baseline = if canonical.exists() {
            let mode = file_mode_for_path(&canonical).unwrap_or(FileMode::Regular);
            let content = read_blob_bytes(&canonical, mode)?;
            let oid = if mode == FileMode::Symlink {
                git_blob_sha1_hex(&content)
            } else {
                self.git_blob_oid_for_path(&canonical)
                    .unwrap_or_else(|| git_blob_sha1_hex(&content))
            };

            BaselineFileInfo {
                path: canonical.clone(),
                content,
                mode,
                oid,
            }
        } else {
            // File doesn't exist yet - empty baseline
            BaselineFileInfo {
                path: canonical,
                content: Vec::new(),
                mode: FileMode::Regular,
                oid: ZERO_OID.to_string(),
            }
        };

        self.baseline_info.insert(internal, baseline);
        Ok(())
    }

    /// Snapshot all files in a directory (non-recursive).
    pub fn snapshot_directory(&mut self, dir: &Path) -> io::Result<()> {
        let entries = fs::read_dir(dir)?;

        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() {
                self.snapshot_file(&path)?;
            }
        }

        Ok(())
    }

    /// Snapshot all files in a directory recursively.
    pub fn snapshot_directory_recursive(&mut self, dir: &Path) -> io::Result<()> {
        self.snapshot_directory_impl(dir, true)
    }

    fn snapshot_directory_impl(&mut self, dir: &Path, recursive: bool) -> io::Result<()> {
        let entries = fs::read_dir(dir)?;

        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() || path.is_symlink() {
                self.snapshot_file(&path)?;
            } else if recursive && path.is_dir() {
                // Skip hidden directories and common build directories
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if !name.starts_with('.') && name != "target" && name != "node_modules" {
                    self.snapshot_directory_impl(&path, true)?;
                }
            }
        }

        Ok(())
    }

    /// Track a rename operation.
    pub fn track_rename(&mut self, from: &Path, to: &Path) -> io::Result<()> {
        let from_canonical = self.canonicalize_path(from);
        let to_canonical = self.canonicalize_path(to);

        // Ensure we have a baseline for the source
        if !self.external_to_internal.contains_key(&from_canonical) {
            self.snapshot_file(from)?;
        }

        // Get the internal ID
        if let Some(internal) = self.external_to_internal.get(&from_canonical).cloned() {
            // Update mappings
            self.external_to_internal.remove(&from_canonical);
            self.external_to_internal
                .insert(to_canonical.clone(), internal.clone());
            self.internal_to_current.insert(internal, to_canonical);
        }

        Ok(())
    }

    /// Generate a unified diff for a single file.
    ///
    /// Returns `Ok(None)` if the file hasn't changed.
    pub fn generate_diff(&self, path: &Path) -> io::Result<Option<String>> {
        let canonical = self.canonicalize_path(path);

        let internal = match self.external_to_internal.get(&canonical) {
            Some(id) => id.clone(),
            None => return Ok(None),
        };

        let baseline = match self.baseline_info.get(&internal) {
            Some(info) => info,
            None => return Ok(None),
        };

        let current_path = self
            .internal_to_current
            .get(&internal)
            .cloned()
            .unwrap_or_else(|| canonical.clone());

        let current_mode = file_mode_for_path(&current_path).unwrap_or(FileMode::Regular);
        let current_content = if current_path.exists() {
            Some(read_blob_bytes(&current_path, current_mode)?)
        } else {
            None
        };

        // No change
        if baseline.oid != ZERO_OID
            && current_content.as_deref() == Some(baseline.content.as_slice())
        {
            return Ok(None);
        }

        // Generate diff
        let diff = self.compute_file_diff(baseline, &current_path, current_content.as_deref());
        if diff.is_empty() {
            Ok(None)
        } else {
            Ok(Some(diff))
        }
    }

    /// Get all changes tracked by this tracker.
    pub fn get_all_changes(&self) -> Vec<FileChange> {
        let mut changes = Vec::new();

        // Sort by path for consistent output
        let mut sorted_internals: Vec<_> = self.baseline_info.keys().cloned().collect();
        sorted_internals.sort_by_key(|internal| {
            self.internal_to_current
                .get(internal)
                .cloned()
                .unwrap_or_default()
        });

        for internal in sorted_internals {
            let baseline = match self.baseline_info.get(&internal) {
                Some(b) => b,
                None => continue,
            };

            let current_path = self
                .internal_to_current
                .get(&internal)
                .cloned()
                .unwrap_or_else(|| baseline.path.clone());

            let current_mode = file_mode_for_path(&current_path).unwrap_or(FileMode::Regular);
            let current_content = if current_path.exists() {
                read_blob_bytes(&current_path, current_mode).ok()
            } else {
                None
            };

            // Determine change type
            let change_type = self.determine_change_type(baseline, &current_path, &current_content);

            if let Some(change_type) = change_type {
                let diff =
                    self.compute_file_diff(baseline, &current_path, current_content.as_deref());

                changes.push(FileChange {
                    path: current_path,
                    change_type,
                    diff: if diff.is_empty() { None } else { Some(diff) },
                });
            }
        }

        changes
    }

    /// Get the unified diff for all tracked changes.
    pub fn get_unified_diff(&mut self) -> io::Result<Option<String>> {
        let mut aggregated = String::new();

        // Sort by path for consistent output
        let mut sorted_internals: Vec<_> = self.baseline_info.keys().cloned().collect();
        sorted_internals.sort_by_key(|internal| {
            self.get_path_for_internal(internal)
                .map(|p| self.relative_to_git_root_str(&p))
                .unwrap_or_default()
        });

        for internal in sorted_internals {
            let diff = self.get_file_diff(&internal);
            if !diff.is_empty() {
                aggregated.push_str(&diff);
                if !aggregated.ends_with('\n') {
                    aggregated.push('\n');
                }
            }
        }

        if aggregated.trim().is_empty() {
            Ok(None)
        } else {
            Ok(Some(aggregated))
        }
    }

    fn get_path_for_internal(&self, internal: &str) -> Option<PathBuf> {
        self.internal_to_current.get(internal).cloned().or_else(|| {
            self.baseline_info
                .get(internal)
                .map(|info| info.path.clone())
        })
    }

    fn get_file_diff(&mut self, internal: &str) -> String {
        let mut aggregated = String::new();

        let (baseline_path, baseline_mode, left_oid) = {
            if let Some(info) = self.baseline_info.get(internal) {
                (info.path.clone(), info.mode, info.oid.clone())
            } else {
                return aggregated;
            }
        };

        let current_path = match self.get_path_for_internal(internal) {
            Some(p) => p,
            None => return aggregated,
        };

        let current_mode = file_mode_for_path(&current_path).unwrap_or(FileMode::Regular);
        let right_bytes = read_blob_bytes(&current_path, current_mode).ok();

        let left_display = self.relative_to_git_root_str(&baseline_path);
        let right_display = self.relative_to_git_root_str(&current_path);

        let right_oid = if let Some(ref b) = right_bytes {
            if current_mode == FileMode::Symlink {
                git_blob_sha1_hex(b)
            } else {
                self.git_blob_oid_for_path(&current_path)
                    .unwrap_or_else(|| git_blob_sha1_hex(b))
            }
        } else {
            ZERO_OID.to_string()
        };

        // Borrow baseline content after all &mut self uses
        let left_present = left_oid.as_str() != ZERO_OID;
        let left_bytes: Option<&[u8]> = if left_present {
            self.baseline_info
                .get(internal)
                .map(|i| i.content.as_slice())
        } else {
            None
        };

        // No change
        if left_bytes == right_bytes.as_deref() {
            return aggregated;
        }

        aggregated.push_str(&format!("diff --git a/{left_display} b/{right_display}\n"));

        let is_add = !left_present && right_bytes.is_some();
        let is_delete = left_present && right_bytes.is_none();

        if is_add {
            aggregated.push_str(&format!("new file mode {current_mode}\n"));
        } else if is_delete {
            aggregated.push_str(&format!("deleted file mode {baseline_mode}\n"));
        } else if baseline_mode != current_mode {
            aggregated.push_str(&format!("old mode {baseline_mode}\n"));
            aggregated.push_str(&format!("new mode {current_mode}\n"));
        }

        let left_text = left_bytes.and_then(|b| std::str::from_utf8(b).ok());
        let right_text = right_bytes
            .as_deref()
            .and_then(|b| std::str::from_utf8(b).ok());

        let can_text_diff = matches!(
            (left_text, right_text, is_add, is_delete),
            (Some(_), Some(_), _, _) | (_, Some(_), true, _) | (Some(_), _, _, true)
        );

        if can_text_diff {
            let l = left_text.unwrap_or("");
            let r = right_text.unwrap_or("");

            aggregated.push_str(&format!("index {}..{}\n", &left_oid[..7], &right_oid[..7]));

            let old_header = if left_present {
                format!("a/{left_display}")
            } else {
                DEV_NULL.to_string()
            };
            let new_header = if right_bytes.is_some() {
                format!("b/{right_display}")
            } else {
                DEV_NULL.to_string()
            };

            let diff = similar::TextDiff::from_lines(l, r);
            let unified = diff
                .unified_diff()
                .context_radius(3)
                .header(&old_header, &new_header)
                .to_string();

            aggregated.push_str(&unified);
        } else {
            // Binary file
            aggregated.push_str(&format!("index {}..{}\n", &left_oid[..7], &right_oid[..7]));
            let old_header = if left_present {
                format!("a/{left_display}")
            } else {
                DEV_NULL.to_string()
            };
            let new_header = if right_bytes.is_some() {
                format!("b/{right_display}")
            } else {
                DEV_NULL.to_string()
            };
            aggregated.push_str(&format!("--- {old_header}\n"));
            aggregated.push_str(&format!("+++ {new_header}\n"));
            aggregated.push_str("Binary files differ\n");
        }

        aggregated
    }

    fn compute_file_diff(
        &self,
        baseline: &BaselineFileInfo,
        current_path: &Path,
        current_content: Option<&[u8]>,
    ) -> String {
        let mut diff = String::new();

        let baseline_text = std::str::from_utf8(&baseline.content).ok();
        let current_text = current_content.and_then(|c| std::str::from_utf8(c).ok());

        let left_display = path_to_display(&baseline.path);
        let right_display = path_to_display(current_path);

        let is_add = baseline.oid == ZERO_OID && current_content.is_some();
        let is_delete = baseline.oid != ZERO_OID && current_content.is_none();

        let current_mode = file_mode_for_path(current_path).unwrap_or(FileMode::Regular);
        let right_oid = current_content
            .map(git_blob_sha1_hex)
            .unwrap_or_else(|| ZERO_OID.to_string());

        diff.push_str(&format!("diff --git a/{left_display} b/{right_display}\n"));

        if is_add {
            diff.push_str(&format!("new file mode {current_mode}\n"));
        } else if is_delete {
            diff.push_str(&format!("deleted file mode {}\n", baseline.mode));
        } else if baseline.mode != current_mode {
            diff.push_str(&format!("old mode {}\n", baseline.mode));
            diff.push_str(&format!("new mode {current_mode}\n"));
        }

        // Check if rename
        if baseline.path != *current_path {
            diff.push_str(&format!(
                "rename from {}\n",
                path_to_display(&baseline.path)
            ));
            diff.push_str(&format!("rename to {}\n", path_to_display(current_path)));
        }

        let can_text_diff = match (baseline_text, current_text, is_add, is_delete) {
            (Some(_), Some(_), _, _) => true,
            (_, Some(_), true, _) => true,
            (Some(_), _, _, true) => true,
            _ => false,
        };

        if can_text_diff {
            let l = baseline_text.unwrap_or("");
            let r = current_text.unwrap_or("");

            diff.push_str(&format!(
                "index {}..{}\n",
                &baseline.oid[..7.min(baseline.oid.len())],
                &right_oid[..7.min(right_oid.len())]
            ));

            let old_header = if baseline.oid != ZERO_OID {
                format!("a/{left_display}")
            } else {
                DEV_NULL.to_string()
            };
            let new_header = if current_content.is_some() {
                format!("b/{right_display}")
            } else {
                DEV_NULL.to_string()
            };

            let text_diff = similar::TextDiff::from_lines(l, r);
            let unified = text_diff
                .unified_diff()
                .context_radius(3)
                .header(&old_header, &new_header)
                .to_string();

            diff.push_str(&unified);
        } else {
            // Binary files
            diff.push_str(&format!(
                "index {}..{}\n",
                &baseline.oid[..7.min(baseline.oid.len())],
                &right_oid[..7.min(right_oid.len())]
            ));

            let old_header = if baseline.oid != ZERO_OID {
                format!("a/{left_display}")
            } else {
                DEV_NULL.to_string()
            };
            let new_header = if current_content.is_some() {
                format!("b/{right_display}")
            } else {
                DEV_NULL.to_string()
            };

            diff.push_str(&format!("--- {old_header}\n"));
            diff.push_str(&format!("+++ {new_header}\n"));
            diff.push_str("Binary files differ\n");
        }

        diff
    }

    fn determine_change_type(
        &self,
        baseline: &BaselineFileInfo,
        current_path: &Path,
        current_content: &Option<Vec<u8>>,
    ) -> Option<ChangeType> {
        let was_new = baseline.oid == ZERO_OID;
        let exists_now = current_content.is_some();
        let was_renamed = baseline.path != *current_path;

        match (was_new, exists_now, was_renamed) {
            (true, true, _) => Some(ChangeType::Created),
            (false, false, _) => Some(ChangeType::Deleted),
            (false, true, true) => Some(ChangeType::Renamed {
                from: baseline.path.clone(),
            }),
            (false, true, false) => {
                // Check if content actually changed
                if current_content.as_deref() == Some(&baseline.content[..]) {
                    None
                } else {
                    Some(ChangeType::Modified)
                }
            }
            (true, false, _) => None, // Was new but got deleted - no net change
        }
    }

    fn canonicalize_path(&self, path: &Path) -> PathBuf {
        // Try to canonicalize the full path first
        if let Ok(canonical) = dunce::canonicalize(path) {
            return canonical;
        }

        // If that fails (file doesn't exist), canonicalize the parent and append filename
        // This ensures consistent paths even for non-existent files
        if let Some(parent) = path.parent() {
            if let Ok(canonical_parent) = dunce::canonicalize(parent) {
                if let Some(filename) = path.file_name() {
                    return canonical_parent.join(filename);
                }
            }
        }

        // Fallback to the original path
        path.to_path_buf()
    }

    /// Find the git worktree root for a path.
    fn find_git_root_cached(&mut self, start: &Path) -> Option<PathBuf> {
        let dir = if start.is_dir() {
            start
        } else {
            start.parent()?
        };

        // Check cache
        if let Some(root) = self
            .git_root_cache
            .iter()
            .find(|r| dir.starts_with(r))
            .cloned()
        {
            return Some(root);
        }

        // Walk up to find .git
        let mut cur = dir.to_path_buf();
        loop {
            let git_marker = cur.join(".git");
            if git_marker.is_dir() || git_marker.is_file() {
                if !self.git_root_cache.iter().any(|r| r == &cur) {
                    self.git_root_cache.push(cur.clone());
                }
                return Some(cur);
            }

            #[cfg(windows)]
            {
                if is_windows_drive_or_unc_root(&cur) {
                    return None;
                }
            }

            if let Some(parent) = cur.parent() {
                cur = parent.to_path_buf();
            } else {
                return None;
            }
        }
    }

    fn relative_to_git_root_str(&mut self, path: &Path) -> String {
        let s = if let Some(root) = self.find_git_root_cached(path) {
            if let Ok(rel) = path.strip_prefix(&root) {
                rel.display().to_string()
            } else {
                path.display().to_string()
            }
        } else {
            path.display().to_string()
        };
        s.replace('\\', "/")
    }

    fn git_blob_oid_for_path(&mut self, path: &Path) -> Option<String> {
        let root = self.find_git_root_cached(path)?;
        let rel = path.strip_prefix(&root).unwrap_or(path);

        let output = Command::new("git")
            .arg("-C")
            .arg(&root)
            .arg("hash-object")
            .arg("--")
            .arg(rel)
            .output()
            .ok()?;

        if !output.status.success() {
            return None;
        }

        let s = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if s.len() == 40 { Some(s) } else { None }
    }
}

// === Helper Functions ===

/// Compute Git SHA-1 blob object ID for content.
fn git_blob_sha1_hex(data: &[u8]) -> String {
    // Git blob hash: sha1("blob <len>\0<data>")
    let header = format!("blob {}\0", data.len());
    let mut hasher = Sha1::new();
    hasher.update(header.as_bytes());
    hasher.update(data);
    format!("{:x}", hasher.finalize())
}

/// Get the file mode for a path.
#[cfg(unix)]
fn file_mode_for_path(path: &Path) -> Option<FileMode> {
    use std::os::unix::fs::PermissionsExt;

    let meta = fs::symlink_metadata(path).ok()?;
    let ft = meta.file_type();

    if ft.is_symlink() {
        return Some(FileMode::Symlink);
    }

    let mode = meta.permissions().mode();
    let is_exec = (mode & 0o111) != 0;

    Some(if is_exec {
        FileMode::Executable
    } else {
        FileMode::Regular
    })
}

#[cfg(not(unix))]
fn file_mode_for_path(path: &Path) -> Option<FileMode> {
    // Check for symlink on Windows
    if let Ok(meta) = fs::symlink_metadata(path) {
        if meta.file_type().is_symlink() {
            return Some(FileMode::Symlink);
        }
    }
    Some(FileMode::Regular)
}

/// Read file content as bytes, handling symlinks specially.
fn read_blob_bytes(path: &Path, mode: FileMode) -> io::Result<Vec<u8>> {
    if !path.exists() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("File not found: {}", path.display()),
        ));
    }

    if mode == FileMode::Symlink {
        read_symlink_blob_bytes(path)
    } else {
        fs::read(path)
    }
}

#[cfg(unix)]
fn read_symlink_blob_bytes(path: &Path) -> io::Result<Vec<u8>> {
    use std::os::unix::ffi::OsStrExt;
    let target = fs::read_link(path)?;
    Ok(target.as_os_str().as_bytes().to_vec())
}

#[cfg(not(unix))]
fn read_symlink_blob_bytes(path: &Path) -> io::Result<Vec<u8>> {
    // On Windows, read the symlink target as a string
    let target = fs::read_link(path)?;
    Ok(target.to_string_lossy().as_bytes().to_vec())
}

/// Convert a path to a display string (forward slashes).
fn path_to_display(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

#[cfg(windows)]
fn is_windows_drive_or_unc_root(p: &Path) -> bool {
    use std::path::Component;
    let mut comps = p.components();
    matches!(
        (comps.next(), comps.next(), comps.next()),
        (Some(Component::Prefix(_)), Some(Component::RootDir), None)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_new_tracker() {
        let tracker = TurnDiffTracker::new("test-turn".to_string());
        assert_eq!(tracker.turn_id(), "test-turn");
    }

    #[test]
    fn test_snapshot_and_diff_new_file() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("new.txt");

        let mut tracker = TurnDiffTracker::new("test".to_string());

        // Snapshot non-existent file
        tracker.snapshot_file(&file).unwrap();

        // Create the file
        fs::write(&file, "hello\n").unwrap();

        // Generate diff
        let diff = tracker.generate_diff(&file).unwrap().unwrap();
        assert!(diff.contains("new file mode"));
        assert!(diff.contains("+hello"));
    }

    #[test]
    fn test_snapshot_and_diff_modified_file() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("existing.txt");

        // Create initial file
        fs::write(&file, "line1\n").unwrap();

        let mut tracker = TurnDiffTracker::new("test".to_string());
        tracker.snapshot_file(&file).unwrap();

        // Modify the file
        fs::write(&file, "line1\nline2\n").unwrap();

        // Generate diff
        let diff = tracker.generate_diff(&file).unwrap().unwrap();
        assert!(diff.contains("+line2"));
    }

    #[test]
    fn test_snapshot_and_diff_deleted_file() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("to_delete.txt");

        // Create initial file
        fs::write(&file, "content\n").unwrap();

        let mut tracker = TurnDiffTracker::new("test".to_string());
        tracker.snapshot_file(&file).unwrap();

        // Delete the file
        fs::remove_file(&file).unwrap();

        // Generate diff
        let diff = tracker.generate_diff(&file).unwrap().unwrap();
        assert!(diff.contains("deleted file mode"));
        assert!(diff.contains("-content"));
    }

    #[test]
    fn test_no_change_returns_none() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("unchanged.txt");

        fs::write(&file, "same\n").unwrap();

        let mut tracker = TurnDiffTracker::new("test".to_string());
        tracker.snapshot_file(&file).unwrap();

        // No changes
        let diff = tracker.generate_diff(&file).unwrap();
        assert!(diff.is_none());
    }

    #[test]
    fn test_binary_file_diff() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("binary.dat");

        // Create binary file
        fs::write(&file, vec![0xff, 0xfe, 0x00, 0x01]).unwrap();

        let mut tracker = TurnDiffTracker::new("test".to_string());
        tracker.snapshot_file(&file).unwrap();

        // Modify binary file
        fs::write(&file, vec![0x00, 0x01, 0x02, 0x03]).unwrap();

        let diff = tracker.generate_diff(&file).unwrap().unwrap();
        assert!(diff.contains("Binary files differ"));
    }

    #[test]
    fn test_get_all_changes() {
        let dir = tempdir().unwrap();
        let file1 = dir.path().join("a.txt");
        let file2 = dir.path().join("b.txt");

        fs::write(&file1, "content1\n").unwrap();

        let mut tracker = TurnDiffTracker::new("test".to_string());
        tracker.snapshot_file(&file1).unwrap();
        tracker.snapshot_file(&file2).unwrap();

        // Modify file1, create file2
        fs::write(&file1, "modified\n").unwrap();
        fs::write(&file2, "new file\n").unwrap();

        let changes = tracker.get_all_changes();
        assert_eq!(changes.len(), 2);
    }

    #[test]
    fn test_git_blob_sha1() {
        // Known test case: "hello\n" -> blob hash
        let hash = git_blob_sha1_hex(b"hello\n");
        assert_eq!(hash.len(), 40);
        // Verify it's a valid hex string
        assert!(hash.chars().all(|c| c.is_ascii_hexdigit()));
    }
}
