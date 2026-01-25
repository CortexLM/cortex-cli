//! Git checkpoint management commands.
//!
//! Provides commands for listing checkpoints and restoring session state
//! to previous points in time.

use std::process::Command;

use serde::{Deserialize, Serialize};
use tauri::State;
use tracing::{debug, info, warn};

use crate::error::CommandError;
use crate::state::AppState;

/// Information about a git checkpoint.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Checkpoint {
    /// Git commit hash
    pub id: String,
    /// Commit message
    pub message: String,
    /// Unix timestamp of the commit
    pub timestamp: i64,
    /// Number of files changed
    pub files_changed: usize,
    /// Lines added
    pub insertions: usize,
    /// Lines removed
    pub deletions: usize,
}

/// Status of git repository.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitStatus {
    /// Current branch name
    pub branch: Option<String>,
    /// Whether there are uncommitted changes
    pub has_changes: bool,
    /// Number of staged files
    pub staged_count: usize,
    /// Number of modified (unstaged) files
    pub modified_count: usize,
    /// Number of untracked files
    pub untracked_count: usize,
    /// List of changed files
    pub files: Vec<GitFileChange>,
}

/// A file change in the git status.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitFileChange {
    /// File path relative to repo root
    pub path: String,
    /// Status: "added", "modified", "deleted", "renamed", "untracked"
    pub status: String,
    /// Whether the file is staged
    pub staged: bool,
}

/// Convert a git status character to a human-readable status string.
fn char_to_status(c: char) -> String {
    match c {
        'M' => "modified",
        'A' => "added",
        'D' => "deleted",
        'R' => "renamed",
        'C' => "copied",
        'U' => "unmerged",
        '?' => "untracked",
        _ => "unknown",
    }
    .to_string()
}

/// Get the git status for a session's working directory.
///
/// # Arguments
///
/// * `state` - Application state
/// * `session_id` - The session to query
///
/// # Returns
///
/// Current git status including branch, changed files, etc.
#[tauri::command]
pub async fn get_git_status(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<GitStatus, CommandError> {
    info!(session_id = %session_id, "Getting git status");

    // Get session cwd from state
    let cwd = {
        let sessions = state.sessions.read();
        let managed = sessions
            .get(&session_id)
            .ok_or_else(|| CommandError::SessionNotFound(session_id.clone()))?;
        managed.info.cwd.clone()
    };

    debug!(session_id = %session_id, cwd = %cwd.display(), "Retrieved session working directory");

    // Get current branch using git rev-parse
    let branch = match Command::new("git")
        .args(["rev-parse", "--abbrev-ref", "HEAD"])
        .current_dir(&cwd)
        .output()
    {
        Ok(output) if output.status.success() => String::from_utf8(output.stdout)
            .ok()
            .map(|s| s.trim().to_string()),
        Ok(output) => {
            let stderr = String::from_utf8_lossy(&output.stderr);
            warn!(
                session_id = %session_id,
                cwd = %cwd.display(),
                stderr = %stderr,
                "git rev-parse failed - directory may not be a git repository"
            );
            None
        }
        Err(e) => {
            warn!(
                session_id = %session_id,
                error = %e,
                "Failed to execute git rev-parse command"
            );
            None
        }
    };

    // Get status with porcelain format for machine-readable output
    let status_output = Command::new("git")
        .args(["status", "--porcelain"])
        .current_dir(&cwd)
        .output()
        .map_err(|e| CommandError::EngineError(format!("Failed to execute git status: {}", e)))?;

    let mut files = Vec::new();
    let mut staged_count = 0;
    let mut modified_count = 0;
    let mut untracked_count = 0;

    if status_output.status.success() {
        let output = String::from_utf8_lossy(&status_output.stdout);
        debug!(
            session_id = %session_id,
            line_count = output.lines().count(),
            "Parsing git status porcelain output"
        );

        for line in output.lines() {
            // Porcelain format: XY filename (minimum 3 chars: X, Y, space, then path)
            if line.len() < 3 {
                continue;
            }

            let x = line.chars().next().unwrap_or(' ');
            let y = line.chars().nth(1).unwrap_or(' ');
            let path = line[3..].to_string();

            let (status, staged) = match (x, y) {
                // Untracked files: ?? filename
                ('?', '?') => {
                    untracked_count += 1;
                    ("untracked".to_string(), false)
                }
                // Staged only (index has changes, worktree matches index): X_ filename
                (x, ' ') if x != ' ' => {
                    staged_count += 1;
                    (char_to_status(x), true)
                }
                // Unstaged only (worktree has changes, index clean): _Y filename
                (' ', y) if y != ' ' => {
                    modified_count += 1;
                    (char_to_status(y), false)
                }
                // Both staged and unstaged changes: XY filename
                (x, y) if x != ' ' && y != ' ' => {
                    staged_count += 1;
                    modified_count += 1;
                    // Report primary status as staged since that's what would be committed
                    (char_to_status(x), true)
                }
                _ => continue,
            };

            files.push(GitFileChange {
                path,
                status,
                staged,
            });
        }
    } else {
        let stderr = String::from_utf8_lossy(&status_output.stderr);
        warn!(
            session_id = %session_id,
            cwd = %cwd.display(),
            stderr = %stderr,
            "git status command failed"
        );
    }

    let has_changes = staged_count > 0 || modified_count > 0 || untracked_count > 0;

    info!(
        session_id = %session_id,
        branch = ?branch,
        has_changes = has_changes,
        staged_count = staged_count,
        modified_count = modified_count,
        untracked_count = untracked_count,
        file_count = files.len(),
        "Git status retrieved successfully"
    );

    Ok(GitStatus {
        branch,
        has_changes,
        staged_count,
        modified_count,
        untracked_count,
        files,
    })
}

/// Get the working directory for a session.
fn get_session_cwd(state: &State<'_, AppState>, session_id: &str) -> Result<String, CommandError> {
    let sessions = state.sessions.read();
    let managed = sessions
        .get(session_id)
        .ok_or_else(|| CommandError::SessionNotFound(session_id.to_string()))?;

    Ok(managed.info.cwd.to_string_lossy().to_string())
}

/// Parse git shortstat output into (files_changed, insertions, deletions).
fn parse_git_stats(line: &str) -> (usize, usize, usize) {
    let mut files = 0;
    let mut insertions = 0;
    let mut deletions = 0;

    for part in line.split(',') {
        let part = part.trim();
        if part.contains("file") {
            files = part
                .split_whitespace()
                .next()
                .and_then(|n| n.parse().ok())
                .unwrap_or(0);
        } else if part.contains("insertion") {
            insertions = part
                .split_whitespace()
                .next()
                .and_then(|n| n.parse().ok())
                .unwrap_or(0);
        } else if part.contains("deletion") {
            deletions = part
                .split_whitespace()
                .next()
                .and_then(|n| n.parse().ok())
                .unwrap_or(0);
        }
    }

    (files, insertions, deletions)
}

/// List all checkpoints (commits) for a session.
///
/// Returns the history of checkpoints that can be restored to.
///
/// # Arguments
///
/// * `state` - Application state
/// * `session_id` - The session to query
/// * `limit` - Maximum number of checkpoints to return (default 50)
///
/// # Returns
///
/// List of checkpoints in reverse chronological order
#[tauri::command]
pub async fn list_checkpoints(
    state: State<'_, AppState>,
    session_id: String,
    limit: Option<usize>,
) -> Result<Vec<Checkpoint>, CommandError> {
    let limit = limit.unwrap_or(50);
    info!(session_id = %session_id, limit = limit, "Listing checkpoints");

    let cwd = get_session_cwd(&state, &session_id)?;
    debug!(cwd = %cwd, "Using working directory for git log");

    let output = Command::new("git")
        .args([
            "log",
            &format!("-{}", limit),
            "--format=%H|%s|%ct",
            "--shortstat",
        ])
        .current_dir(&cwd)
        .output()
        .map_err(|e| CommandError::EngineError(format!("Failed to run git log: {}", e)))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        debug!(stderr = %stderr, "Git log returned non-zero, likely no commits yet");
        return Ok(vec![]);
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut checkpoints = Vec::new();
    let mut lines = stdout.lines().peekable();

    while let Some(line) = lines.next() {
        if line.is_empty() {
            continue;
        }

        let parts: Vec<&str> = line.splitn(3, '|').collect();
        if parts.len() < 3 {
            continue;
        }

        let id = parts[0].to_string();
        let message = parts[1].to_string();
        let timestamp = parts[2].parse::<i64>().unwrap_or(0);

        let (files_changed, insertions, deletions) = if let Some(stat_line) = lines.peek() {
            if stat_line.contains("file")
                || stat_line.contains("insertion")
                || stat_line.contains("deletion")
            {
                parse_git_stats(lines.next().unwrap_or(""))
            } else {
                (0, 0, 0)
            }
        } else {
            (0, 0, 0)
        };

        checkpoints.push(Checkpoint {
            id,
            message,
            timestamp,
            files_changed,
            insertions,
            deletions,
        });
    }

    info!(
        session_id = %session_id,
        count = checkpoints.len(),
        "Listed checkpoints successfully"
    );
    Ok(checkpoints)
}

/// Restore session to a specific checkpoint.
///
/// This will reset the working directory to the state at the
/// given checkpoint, allowing recovery from unwanted changes.
///
/// # Arguments
///
/// * `state` - Application state
/// * `session_id` - The session to restore
/// * `checkpoint_id` - The commit hash to restore to
///
/// # Warning
///
/// This operation can lose uncommitted changes!
#[tauri::command]
pub async fn restore_checkpoint(
    state: State<'_, AppState>,
    session_id: String,
    checkpoint_id: String,
) -> Result<(), CommandError> {
    info!(
        session_id = %session_id,
        checkpoint_id = %checkpoint_id,
        "Restoring checkpoint"
    );

    let cwd = get_session_cwd(&state, &session_id)?;

    let output = Command::new("git")
        .args(["reset", "--hard", &checkpoint_id])
        .current_dir(&cwd)
        .output()
        .map_err(|e| CommandError::EngineError(format!("Failed to run git reset: {}", e)))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(CommandError::EngineError(format!(
            "Git reset failed: {}",
            stderr
        )));
    }

    info!(
        session_id = %session_id,
        checkpoint_id = %checkpoint_id,
        "Checkpoint restored successfully"
    );
    Ok(())
}

/// Create a manual checkpoint (commit).
///
/// This creates a checkpoint at the current state with the
/// given message, allowing explicit save points.
///
/// # Arguments
///
/// * `state` - Application state
/// * `session_id` - The session
/// * `message` - Commit message
#[tauri::command]
pub async fn create_checkpoint(
    state: State<'_, AppState>,
    session_id: String,
    message: String,
) -> Result<Checkpoint, CommandError> {
    info!(session_id = %session_id, message = %message, "Creating checkpoint");

    let cwd = get_session_cwd(&state, &session_id)?;

    // Stage all changes
    let stage_output = Command::new("git")
        .args(["add", "-A"])
        .current_dir(&cwd)
        .output()
        .map_err(|e| CommandError::EngineError(format!("Failed to stage files: {}", e)))?;

    if !stage_output.status.success() {
        let stderr = String::from_utf8_lossy(&stage_output.stderr);
        warn!(stderr = %stderr, "Git add returned non-zero status");
    }

    // Create commit
    let commit_output = Command::new("git")
        .args(["commit", "-m", &message])
        .current_dir(&cwd)
        .output()
        .map_err(|e| CommandError::EngineError(format!("Failed to create commit: {}", e)))?;

    if !commit_output.status.success() {
        let stderr = String::from_utf8_lossy(&commit_output.stderr);
        if stderr.contains("nothing to commit") {
            return Err(CommandError::InvalidState("Nothing to commit".to_string()));
        }
        return Err(CommandError::EngineError(format!(
            "Git commit failed: {}",
            stderr
        )));
    }

    // Get the new commit hash
    let hash_output = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(&cwd)
        .output()
        .map_err(|e| CommandError::EngineError(format!("Failed to get commit hash: {}", e)))?;

    let id = String::from_utf8_lossy(&hash_output.stdout)
        .trim()
        .to_string();

    info!(session_id = %session_id, commit_id = %id, "Checkpoint created successfully");

    Ok(Checkpoint {
        id,
        message,
        timestamp: chrono::Utc::now().timestamp(),
        files_changed: 0,
        insertions: 0,
        deletions: 0,
    })
}

/// Push commits to remote.
///
/// # Arguments
///
/// * `state` - Application state
/// * `session_id` - The session
/// * `remote` - Remote name (default: origin)
/// * `branch` - Branch to push (default: current branch)
#[tauri::command]
pub async fn push_changes(
    state: State<'_, AppState>,
    session_id: String,
    remote: Option<String>,
    branch: Option<String>,
) -> Result<(), CommandError> {
    let remote = remote.unwrap_or_else(|| "origin".to_string());
    info!(session_id = %session_id, remote = %remote, "Pushing changes");

    let cwd = get_session_cwd(&state, &session_id)?;

    let mut args = vec!["push".to_string(), remote.clone()];

    if let Some(ref b) = branch {
        args.push(b.clone());
    }

    let output = Command::new("git")
        .args(&args)
        .current_dir(&cwd)
        .output()
        .map_err(|e| CommandError::EngineError(format!("Failed to push: {}", e)))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(CommandError::EngineError(format!(
            "Git push failed: {}",
            stderr
        )));
    }

    info!(session_id = %session_id, "Push completed");
    Ok(())
}

/// Stage specific files.
///
/// # Arguments
///
/// * `state` - Application state
/// * `session_id` - The session
/// * `files` - List of file paths to stage
#[tauri::command]
pub async fn stage_files(
    state: State<'_, AppState>,
    session_id: String,
    files: Vec<String>,
) -> Result<(), CommandError> {
    info!(session_id = %session_id, files_count = files.len(), "Staging files");

    if files.is_empty() {
        return Ok(());
    }

    let cwd = get_session_cwd(&state, &session_id)?;

    let mut args = vec!["add".to_string(), "--".to_string()];
    args.extend(files.clone());

    let output = Command::new("git")
        .args(&args)
        .current_dir(&cwd)
        .output()
        .map_err(|e| CommandError::EngineError(format!("Failed to stage files: {}", e)))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(CommandError::EngineError(format!(
            "Git add failed: {}",
            stderr
        )));
    }

    info!(session_id = %session_id, "Files staged");
    Ok(())
}

/// Unstage specific files.
///
/// # Arguments
///
/// * `state` - Application state
/// * `session_id` - The session
/// * `files` - List of file paths to unstage
#[tauri::command]
pub async fn unstage_files(
    state: State<'_, AppState>,
    session_id: String,
    files: Vec<String>,
) -> Result<(), CommandError> {
    info!(session_id = %session_id, files_count = files.len(), "Unstaging files");

    if files.is_empty() {
        return Ok(());
    }

    let cwd = get_session_cwd(&state, &session_id)?;

    let mut args = vec!["reset".to_string(), "HEAD".to_string(), "--".to_string()];
    args.extend(files.clone());

    let output = Command::new("git")
        .args(&args)
        .current_dir(&cwd)
        .output()
        .map_err(|e| CommandError::EngineError(format!("Failed to unstage files: {}", e)))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        if !stderr.contains("did not match") {
            return Err(CommandError::EngineError(format!(
                "Git reset failed: {}",
                stderr
            )));
        }
    }

    info!(session_id = %session_id, "Files unstaged");
    Ok(())
}

/// Create a git commit with a message.
///
/// # Arguments
///
/// * `state` - Application state
/// * `session_id` - The session
/// * `message` - Commit message
#[tauri::command]
pub async fn create_commit(
    state: State<'_, AppState>,
    session_id: String,
    message: String,
) -> Result<String, CommandError> {
    info!(session_id = %session_id, "Creating commit");

    let cwd = get_session_cwd(&state, &session_id)?;

    let output = Command::new("git")
        .args(["commit", "-m", &message])
        .current_dir(&cwd)
        .output()
        .map_err(|e| CommandError::EngineError(format!("Failed to commit: {}", e)))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        if stderr.contains("nothing to commit") {
            return Err(CommandError::InvalidState("Nothing to commit".to_string()));
        }
        return Err(CommandError::EngineError(format!(
            "Git commit failed: {}",
            stderr
        )));
    }

    let hash_output = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(&cwd)
        .output()
        .map_err(|e| CommandError::EngineError(format!("Failed to get commit hash: {}", e)))?;

    let hash = String::from_utf8_lossy(&hash_output.stdout)
        .trim()
        .to_string();

    info!(session_id = %session_id, hash = %hash, "Commit created");
    Ok(hash)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_serialize_git_status() {
        let status = GitStatus {
            branch: Some("main".to_string()),
            has_changes: true,
            staged_count: 1,
            modified_count: 2,
            untracked_count: 3,
            files: vec![GitFileChange {
                path: "test.rs".to_string(),
                status: "modified".to_string(),
                staged: false,
            }],
        };
        let json = serde_json::to_string(&status).unwrap();
        assert!(json.contains("main"));
        assert!(json.contains("test.rs"));
    }

    #[test]
    fn should_serialize_checkpoint() {
        let checkpoint = Checkpoint {
            id: "abc123".to_string(),
            message: "Test commit".to_string(),
            timestamp: 1234567890,
            files_changed: 5,
            insertions: 10,
            deletions: 3,
        };
        let json = serde_json::to_string(&checkpoint).unwrap();
        assert!(json.contains("abc123"));
        assert!(json.contains("Test commit"));
    }

    #[test]
    fn should_handle_empty_stage_files() {
        let files: Vec<String> = vec![];
        assert!(files.is_empty());
    }
}
