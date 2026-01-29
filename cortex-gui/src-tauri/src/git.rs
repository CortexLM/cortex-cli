use git2::build::CheckoutBuilder;
use git2::{
    BranchType, Oid, Repository, RepositoryState, StashApplyOptions, StashFlags, StatusOptions,
};
use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};
use tauri::Emitter;
use tracing::{error, info, warn};

use crate::process_utils;
use std::process::Command;

// ============================================================================
// Git Command Timeout Configuration
// ============================================================================

/// Default timeout for git operations in seconds
const DEFAULT_GIT_TIMEOUT_SECS: u64 = 30;

/// Get the configured git timeout duration
fn get_git_timeout() -> Duration {
    // Allow override via environment variable
    std::env::var("cortex_GIT_TIMEOUT_SECS")
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .map(Duration::from_secs)
        .unwrap_or(Duration::from_secs(DEFAULT_GIT_TIMEOUT_SECS))
}

/// Error type for git command timeout
#[derive(Debug)]
pub struct GitTimeoutError {
    pub command: String,
    pub timeout: Duration,
}

impl std::fmt::Display for GitTimeoutError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Git command '{}' timed out after {:?}",
            self.command, self.timeout
        )
    }
}

impl std::error::Error for GitTimeoutError {}

/// Execute a git command with timeout (synchronous version)
/// Returns the output if successful, or an error if the command times out or fails
fn run_git_command_with_timeout(
    mut command: Command,
    timeout: Duration,
) -> Result<std::process::Output, String> {
    let cmd_str = format!("{:?}", command);

    let mut child = command
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to spawn git command: {}", e))?;

    let start = Instant::now();

    loop {
        match child.try_wait() {
            Ok(Some(_status)) => {
                // Process has exited, collect output
                let output = child
                    .wait_with_output()
                    .map_err(|e| format!("Failed to collect git command output: {}", e))?;
                return Ok(output);
            }
            Ok(None) => {
                // Process still running, check timeout
                if start.elapsed() > timeout {
                    // Kill the process
                    if let Err(e) = child.kill() {
                        warn!("Failed to kill timed out git process: {}", e);
                    }
                    // Wait for the process to actually terminate
                    let _ = child.wait();
                    return Err(format!(
                        "Git command timed out after {:?}: {}",
                        timeout, cmd_str
                    ));
                }
                // Sleep briefly before checking again
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => {
                return Err(format!("Error waiting for git command: {}", e));
            }
        }
    }
}

/// Execute a git command with timeout and return output (convenience function)
fn git_command_with_timeout(args: &[&str], cwd: &Path) -> Result<std::process::Output, String> {
    let mut cmd = process_utils::command("git");
    cmd.args(args).current_dir(cwd);
    run_git_command_with_timeout(cmd, get_git_timeout())
}

/// Execute a git command with timeout, custom environment, and return output
fn git_command_with_timeout_env(
    args: &[&str],
    cwd: &Path,
    env_vars: &[(&str, &str)],
) -> Result<std::process::Output, String> {
    let mut cmd = process_utils::command("git");
    cmd.args(args).current_dir(cwd);
    for (key, value) in env_vars {
        cmd.env(key, value);
    }
    run_git_command_with_timeout(cmd, get_git_timeout())
}

/// Execute a git command with timeout that requires stdin input
fn git_command_with_timeout_stdin(
    args: &[&str],
    cwd: &Path,
    stdin_data: &[u8],
) -> Result<std::process::Output, String> {
    use std::io::Write;

    let timeout = get_git_timeout();
    let cmd_str = format!("git {:?}", args);

    let mut child = process_utils::command("git")
        .args(args)
        .current_dir(cwd)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to spawn git command: {}", e))?;

    // Write stdin data
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(stdin_data)
            .map_err(|e| format!("Failed to write to git stdin: {}", e))?;
        // Closing stdin by dropping it
    }

    let start = Instant::now();

    loop {
        match child.try_wait() {
            Ok(Some(_status)) => {
                let output = child
                    .wait_with_output()
                    .map_err(|e| format!("Failed to collect git command output: {}", e))?;
                return Ok(output);
            }
            Ok(None) => {
                if start.elapsed() > timeout {
                    if let Err(e) = child.kill() {
                        warn!("Failed to kill timed out git process: {}", e);
                    }
                    let _ = child.wait();
                    return Err(format!(
                        "Git command timed out after {:?}: {}",
                        timeout, cmd_str
                    ));
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => {
                return Err(format!("Error waiting for git command: {}", e));
            }
        }
    }
}

// ============================================================================
// Git Status Cache
// ============================================================================

/// Cache entry for git status with timestamp for invalidation
#[derive(Clone)]
struct StatusCacheEntry {
    response: StatusResponse,
    timestamp: Instant,
    head_sha: Option<String>,
}

/// Global cache for git status to avoid repeated expensive operations
/// Key is the repository path, value is cached status with timestamp
static STATUS_CACHE: Lazy<Arc<RwLock<HashMap<String, StatusCacheEntry>>>> =
    Lazy::new(|| Arc::new(RwLock::new(HashMap::new())));

/// Cache TTL - status is considered stale after this duration
const CACHE_TTL: Duration = Duration::from_millis(500);

/// Maximum number of files to include in status response (for large repos)
const MAX_STATUS_FILES: usize = 5000;

/// Check if cached status is still valid
fn get_cached_status(path: &str, current_head: &Option<String>) -> Option<StatusResponse> {
    if let Ok(cache) = STATUS_CACHE.read() {
        if let Some(entry) = cache.get(path) {
            // Check if cache is still fresh
            if entry.timestamp.elapsed() < CACHE_TTL {
                // Also verify HEAD hasn't changed (quick invalidation check)
                if entry.head_sha.as_ref() == current_head.as_ref() {
                    return Some(entry.response.clone());
                }
            }
        }
    }
    None
}

/// Store status in cache
fn cache_status(path: &str, response: StatusResponse, head_sha: Option<String>) {
    if let Ok(mut cache) = STATUS_CACHE.write() {
        // Limit cache size to prevent memory bloat
        if cache.len() > 100 {
            // Remove oldest entries
            let mut entries: Vec<_> = cache
                .iter()
                .map(|(k, v)| (k.clone(), v.timestamp))
                .collect();
            entries.sort_by_key(|(_, t)| *t);
            for (key, _) in entries.into_iter().take(50) {
                cache.remove(&key);
            }
        }

        cache.insert(
            path.to_string(),
            StatusCacheEntry {
                response,
                timestamp: Instant::now(),
                head_sha,
            },
        );
    }
}

// ============================================================================
// Types
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitFile {
    pub path: String,
    pub status: String,
    pub staged: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitBranch {
    pub name: String,
    pub is_head: bool,
    pub is_remote: bool,
    pub upstream: Option<String>,
    pub ahead: Option<u32>,
    pub behind: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitRemote {
    pub name: String,
    pub url: Option<String>,
    pub fetch_url: Option<String>,
    pub push_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitStash {
    pub index: usize,
    pub message: String,
    pub branch: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitCommit {
    pub sha: String,
    pub short_sha: String,
    pub message: String,
    pub author: String,
    pub author_email: String,
    pub date: i64,
}

// ============================================================================
// Cherry-pick Types
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommitFile {
    pub path: String,
    pub status: String, // "added", "modified", "deleted"
    pub additions: u32,
    pub deletions: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CherryPickStatus {
    pub in_progress: bool,
    pub current_commit: Option<String>,
    pub has_conflicts: bool,
}

// ============================================================================
// Rebase Types
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RebaseCommit {
    pub hash: String,
    pub short_hash: String,
    pub message: String,
    pub author: String,
    pub date: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RebaseAction {
    pub hash: String,
    pub action: String, // "pick", "reword", "edit", "squash", "fixup", "drop"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RebaseStatus {
    pub in_progress: bool,
    pub current_commit: Option<String>,
    pub remaining: u32,
    pub total: u32,
    pub has_conflicts: bool,
    pub conflict_files: Vec<String>,
    pub paused_commit: Option<RebaseCommit>,
}

// ============================================================================
// Response Types
// ============================================================================

#[derive(Debug, Serialize)]
pub struct IsRepoResponse {
    #[serde(rename = "isRepo")]
    pub is_repo: bool,
}

#[derive(Debug, Serialize)]
pub struct RootResponse {
    pub root: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StatusResponse {
    pub branch: String,
    pub staged: Vec<GitFile>,
    pub unstaged: Vec<GitFile>,
    pub conflicts: Vec<GitFile>,
    pub ahead: u32,
    pub behind: u32,
    #[serde(rename = "headSha")]
    pub head_sha: Option<String>,
    #[serde(rename = "isMerging")]
    pub is_merging: bool,
    #[serde(rename = "isRebasing")]
    pub is_rebasing: bool,
    /// Indicates if the file list was truncated due to size limits
    #[serde(rename = "truncated", skip_serializing_if = "Option::is_none")]
    pub truncated: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct BranchesResponse {
    pub branches: Vec<GitBranch>,
}

#[derive(Debug, Serialize)]
pub struct RemotesResponse {
    pub remotes: Vec<GitRemote>,
}

#[derive(Debug, Serialize)]
pub struct GitRemoteResponse {
    pub url: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct GitBranchResponse {
    pub branch: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct GitHeadResponse {
    pub sha: String,
}

#[derive(Debug, Serialize)]
pub struct StashesResponse {
    pub stashes: Vec<GitStash>,
}

// ============================================================================
// Helper Functions
// ============================================================================

fn status_to_string(status: git2::Status) -> String {
    if status.is_index_new() || status.is_wt_new() {
        "added".to_string()
    } else if status.is_index_modified() || status.is_wt_modified() {
        "modified".to_string()
    } else if status.is_index_deleted() || status.is_wt_deleted() {
        "deleted".to_string()
    } else if status.is_index_renamed() || status.is_wt_renamed() {
        "renamed".to_string()
    } else if status.is_index_typechange() || status.is_wt_typechange() {
        "typechange".to_string()
    } else if status.is_conflicted() {
        "conflict".to_string()
    } else {
        "unknown".to_string()
    }
}

fn find_repo(path: &str) -> Result<Repository, String> {
    Repository::discover(path).map_err(|e| format!("Not a git repository: {}", e))
}

// ============================================================================
// Tauri Commands
// ============================================================================

#[tauri::command]
pub async fn git_is_repo(path: String) -> Result<IsRepoResponse, String> {
    tokio::task::spawn_blocking(move || {
        let is_repo = Repository::discover(&path).is_ok();
        Ok(IsRepoResponse { is_repo })
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub async fn git_init(path: String, default_branch: Option<String>) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo_path = Path::new(&path);

        // Initialize a new repository
        let repo = Repository::init(repo_path)
            .map_err(|e| format!("Failed to initialize repository: {}", e))?;

        // Set the default branch name if specified
        if let Some(branch_name) = default_branch {
            // Create initial commit to establish the branch
            // First, we need to configure the repo to use the specified default branch
            let mut config = repo
                .config()
                .map_err(|e| format!("Failed to get repo config: {}", e))?;

            config
                .set_str("init.defaultBranch", &branch_name)
                .map_err(|e| format!("Failed to set default branch: {}", e))?;
        }

        info!("Initialized git repository at: {}", path);
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub async fn git_root(path: String) -> Result<RootResponse, String> {
    tokio::task::spawn_blocking(move || match Repository::discover(&path) {
        Ok(repo) => {
            let root = repo.workdir().map(|p| p.to_string_lossy().to_string());
            Ok(RootResponse { root })
        }
        Err(_) => Ok(RootResponse { root: None }),
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub async fn git_status(path: String) -> Result<StatusResponse, String> {
    // Run the blocking git operations in a separate thread to avoid blocking the main thread
    tokio::task::spawn_blocking(move || git_status_sync(&path))
        .await
        .map_err(|e| format!("Task join error: {}", e))?
}

fn git_status_sync(path: &str) -> Result<StatusResponse, String> {
    let repo = find_repo(path)?;

    // Quick HEAD sha check for cache validation
    let head_sha = repo
        .head()
        .ok()
        .and_then(|h| h.target())
        .map(|oid| oid.to_string());

    // Check cache first - return early if valid
    if let Some(cached) = get_cached_status(path, &head_sha) {
        return Ok(cached);
    }

    let mut staged = Vec::new();
    let mut unstaged = Vec::new();
    let mut conflicts = Vec::new();
    let mut truncated = false;
    let mut total_files = 0usize;

    // Get status with optimized options for large repos
    let mut opts = StatusOptions::new();
    opts.include_untracked(true)
        .recurse_untracked_dirs(true)
        .include_ignored(false)
        // Performance optimizations for large repos
        .disable_pathspec_match(true)
        .exclude_submodules(true);

    let statuses = repo
        .statuses(Some(&mut opts))
        .map_err(|e| format!("Failed to get status: {}", e))?;

    for entry in statuses.iter() {
        total_files += 1;

        // Limit total files processed for very large repos
        if total_files > MAX_STATUS_FILES {
            truncated = true;
            break;
        }

        let file_path = entry.path().unwrap_or("").to_string();
        let status = entry.status();

        if status.is_conflicted() {
            conflicts.push(GitFile {
                path: file_path.clone(),
                status: "conflict".to_string(),
                staged: false,
            });
        }

        // Check index (staged) changes
        if status.is_index_new()
            || status.is_index_modified()
            || status.is_index_deleted()
            || status.is_index_renamed()
            || status.is_index_typechange()
        {
            staged.push(GitFile {
                path: file_path.clone(),
                status: status_to_string(status),
                staged: true,
            });
        }

        // Check working tree (unstaged) changes
        if status.is_wt_new()
            || status.is_wt_modified()
            || status.is_wt_deleted()
            || status.is_wt_renamed()
            || status.is_wt_typechange()
        {
            unstaged.push(GitFile {
                path: file_path.clone(),
                status: status_to_string(status),
                staged: false,
            });
        }
    }

    // Get current branch
    let branch = match repo.head() {
        Ok(head) => {
            if head.is_branch() {
                head.shorthand().unwrap_or("HEAD").to_string()
            } else {
                // Detached HEAD
                head.target()
                    .map(|oid| oid.to_string()[..7].to_string())
                    .unwrap_or_else(|| "HEAD".to_string())
            }
        }
        Err(_) => "main".to_string(), // New repo with no commits
    };

    // Get ahead/behind counts
    let (ahead, behind) = get_ahead_behind(&repo).unwrap_or((0, 0));

    // Check merge/rebase state
    let is_merging = repo.state() == git2::RepositoryState::Merge;
    let is_rebasing = matches!(
        repo.state(),
        git2::RepositoryState::Rebase
            | git2::RepositoryState::RebaseInteractive
            | git2::RepositoryState::RebaseMerge
    );

    let response = StatusResponse {
        branch,
        staged,
        unstaged,
        conflicts,
        ahead,
        behind,
        head_sha: head_sha.clone(),
        is_merging,
        is_rebasing,
        truncated: if truncated { Some(true) } else { None },
    };

    // Cache the result
    cache_status(path, response.clone(), head_sha);

    Ok(response)
}

fn get_ahead_behind(repo: &Repository) -> Result<(u32, u32), git2::Error> {
    let head = repo.head()?;
    if !head.is_branch() {
        return Ok((0, 0));
    }

    let local_oid = head
        .target()
        .ok_or_else(|| git2::Error::from_str("No target for HEAD"))?;

    let branch = repo.find_branch(head.shorthand().unwrap_or(""), BranchType::Local)?;

    if let Ok(upstream) = branch.upstream() {
        if let Some(upstream_oid) = upstream.get().target() {
            let (ahead, behind) = repo.graph_ahead_behind(local_oid, upstream_oid)?;
            return Ok((ahead as u32, behind as u32));
        }
    }

    Ok((0, 0))
}

#[tauri::command]
pub async fn git_branches(path: String) -> Result<BranchesResponse, String> {
    tokio::task::spawn_blocking(move || git_branches_sync(&path))
        .await
        .map_err(|e| format!("Task join error: {}", e))?
}

fn git_branches_sync(path: &str) -> Result<BranchesResponse, String> {
    let repo = find_repo(path)?;
    let mut branches = Vec::new();

    // Get local branches
    let local_branches = repo
        .branches(Some(BranchType::Local))
        .map_err(|e| format!("Failed to get branches: {}", e))?;

    for branch_result in local_branches {
        let (branch, _) = branch_result.map_err(|e| format!("Branch error: {}", e))?;
        let name = branch
            .name()
            .map_err(|e| format!("Failed to get branch name: {}", e))?
            .unwrap_or("")
            .to_string();

        let is_head = branch.is_head();

        let upstream = branch
            .upstream()
            .ok()
            .and_then(|u| u.name().ok().flatten().map(|s| s.to_string()));

        let (ahead, behind) = if let Ok(reference) = branch.get().resolve() {
            if let Some(local_oid) = reference.target() {
                if let Ok(upstream_branch) = branch.upstream() {
                    if let Some(upstream_oid) = upstream_branch.get().target() {
                        repo.graph_ahead_behind(local_oid, upstream_oid)
                            .map(|(a, b)| (Some(a as u32), Some(b as u32)))
                            .unwrap_or((None, None))
                    } else {
                        (None, None)
                    }
                } else {
                    (None, None)
                }
            } else {
                (None, None)
            }
        } else {
            (None, None)
        };

        branches.push(GitBranch {
            name,
            is_head,
            is_remote: false,
            upstream,
            ahead,
            behind,
        });
    }

    // Get remote branches
    let remote_branches = repo
        .branches(Some(BranchType::Remote))
        .map_err(|e| format!("Failed to get remote branches: {}", e))?;

    for branch_result in remote_branches {
        let (branch, _) = branch_result.map_err(|e| format!("Branch error: {}", e))?;
        let name = branch
            .name()
            .map_err(|e| format!("Failed to get branch name: {}", e))?
            .unwrap_or("")
            .to_string();

        branches.push(GitBranch {
            name,
            is_head: false,
            is_remote: true,
            upstream: None,
            ahead: None,
            behind: None,
        });
    }

    Ok(BranchesResponse { branches })
}

#[tauri::command]
pub async fn git_remotes(path: String) -> Result<RemotesResponse, String> {
    tokio::task::spawn_blocking(move || git_remotes_sync(&path))
        .await
        .map_err(|e| format!("Task join error: {}", e))?
}

fn git_remotes_sync(path: &str) -> Result<RemotesResponse, String> {
    let repo = find_repo(path)?;
    let mut remotes = Vec::new();

    let remote_names = repo
        .remotes()
        .map_err(|e| format!("Failed to get remotes: {}", e))?;

    for name in remote_names.iter().flatten() {
        if let Ok(remote) = repo.find_remote(name) {
            remotes.push(GitRemote {
                name: name.to_string(),
                url: remote.url().map(|s| s.to_string()),
                fetch_url: remote.url().map(|s| s.to_string()),
                push_url: remote.pushurl().map(|s| s.to_string()),
            });
        }
    }

    Ok(RemotesResponse { remotes })
}

/// Get the primary remote URL (origin or first remote)
#[tauri::command]
pub async fn git_remote(path: String) -> Result<GitRemoteResponse, String> {
    tokio::task::spawn_blocking(move || {
        let repo = find_repo(&path)?;

        let remotes = repo
            .remotes()
            .map_err(|e| format!("Failed to get remotes: {}", e))?;

        // Collect remote names to avoid borrowing issues
        let remote_names: Vec<String> = remotes.iter().flatten().map(|s| s.to_string()).collect();

        // Try to get "origin" first, then fall back to first remote
        let remote_name = remote_names
            .iter()
            .find(|n| *n == "origin")
            .or_else(|| remote_names.first())
            .cloned();

        if let Some(name) = remote_name {
            if let Ok(remote) = repo.find_remote(&name) {
                return Ok(GitRemoteResponse {
                    url: remote.url().map(|s| s.to_string()),
                });
            }
        }

        Ok(GitRemoteResponse { url: None })
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Get current branch name
#[tauri::command]
pub async fn git_branch(path: String) -> Result<GitBranchResponse, String> {
    tokio::task::spawn_blocking(move || {
        let repo = find_repo(&path)?;

        let result = match repo.head() {
            Ok(head) => {
                if head.is_branch() {
                    GitBranchResponse {
                        branch: head.shorthand().map(|s| s.to_string()),
                    }
                } else {
                    // Detached HEAD
                    GitBranchResponse { branch: None }
                }
            }
            Err(e) => {
                // Check if this is an unborn branch (no commits yet)
                if e.code() == git2::ErrorCode::UnbornBranch {
                    // Try to get the configured default branch name
                    let default_branch = repo
                        .config()
                        .ok()
                        .and_then(|c| c.get_string("init.defaultBranch").ok())
                        .unwrap_or_else(|| "main".to_string());
                    GitBranchResponse {
                        branch: Some(default_branch),
                    }
                } else {
                    return Err(format!("Failed to get HEAD: {}", e));
                }
            }
        };
        Ok(result)
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Get current HEAD commit SHA
#[tauri::command]
pub async fn git_head(path: String) -> Result<GitHeadResponse, String> {
    tokio::task::spawn_blocking(move || {
        let repo = find_repo(&path)?;

        let result = match repo.head() {
            Ok(head) => {
                let oid = head.target().ok_or("HEAD has no target")?;
                GitHeadResponse {
                    sha: oid.to_string(),
                }
            }
            Err(e) => {
                if e.code() == git2::ErrorCode::UnbornBranch {
                    // Return empty sha for unborn branch - this is expected
                    GitHeadResponse { sha: String::new() }
                } else {
                    return Err(format!("Failed to get HEAD: {}", e));
                }
            }
        };
        Ok(result)
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub async fn git_stashes(path: String) -> Result<StashesResponse, String> {
    tokio::task::spawn_blocking(move || git_stashes_sync(&path))
        .await
        .map_err(|e| format!("Task join error: {}", e))?
}

fn git_stashes_sync(path: &str) -> Result<StashesResponse, String> {
    let repo = find_repo(path)?;
    let mut stashes = Vec::new();

    // Need mutable repo for stash_foreach
    let mut repo = repo;

    let _ = repo.stash_foreach(|index, message, _oid| {
        stashes.push(GitStash {
            index,
            message: message.to_string(),
            branch: None,
        });
        true
    });

    Ok(StashesResponse { stashes })
}

#[tauri::command]
pub async fn git_log(
    path: String,
    max_count: Option<u32>,
    branch: Option<String>,
) -> Result<Vec<GitCommit>, String> {
    tokio::task::spawn_blocking(move || git_log_sync(&path, max_count, branch))
        .await
        .map_err(|e| format!("Task join error: {}", e))?
}

fn git_log_sync(
    path: &str,
    max_count: Option<u32>,
    branch: Option<String>,
) -> Result<Vec<GitCommit>, String> {
    let repo = find_repo(path)?;
    let mut commits = Vec::new();

    let max = max_count.unwrap_or(100) as usize;

    let mut revwalk = repo
        .revwalk()
        .map_err(|e| format!("Failed to create revwalk: {}", e))?;

    // If branch specified, start from that branch's head
    if let Some(ref branch_name) = branch {
        // Try local branch first
        let branch_oid = repo
            .find_branch(branch_name, BranchType::Local)
            .or_else(|_| repo.find_branch(branch_name, BranchType::Remote))
            .map_err(|e| format!("Branch '{}' not found: {}", branch_name, e))?
            .get()
            .target()
            .ok_or_else(|| format!("Branch '{}' has no target", branch_name))?;

        revwalk
            .push(branch_oid)
            .map_err(|e| format!("Failed to push branch: {}", e))?;
    } else {
        revwalk
            .push_head()
            .map_err(|e| format!("Failed to push HEAD: {}", e))?;
    }

    for (i, oid_result) in revwalk.enumerate() {
        if i >= max {
            break;
        }

        let oid = oid_result.map_err(|e| format!("Revwalk error: {}", e))?;
        let commit = repo
            .find_commit(oid)
            .map_err(|e| format!("Failed to find commit: {}", e))?;

        let sha = oid.to_string();
        let short_sha = sha[..7.min(sha.len())].to_string();
        let message = commit.message().unwrap_or("").to_string();
        let author = commit.author();

        commits.push(GitCommit {
            sha,
            short_sha,
            message,
            author: author.name().unwrap_or("").to_string(),
            author_email: author.email().unwrap_or("").to_string(),
            date: commit.time().seconds(),
        });
    }

    Ok(commits)
}

// ============================================================================
// Git Repository Watcher
// ============================================================================

/// Watch a git repository's .git directory for changes
/// Emits "git:repository-changed" events when changes are detected
#[tauri::command]
pub async fn git_watch_repository(
    path: String,
    app_handle: tauri::AppHandle,
) -> Result<String, String> {
    let watch_id = format!(
        "watch-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis()
    );
    let git_dir = std::path::Path::new(&path).join(".git");

    if !git_dir.exists() {
        return Err("Not a git repository: .git directory not found".to_string());
    }

    let watch_id_clone = watch_id.clone();
    let path_clone = path.clone();

    // Spawn watcher in background thread
    std::thread::spawn(move || {
        use std::time::{Duration, Instant};

        let mut last_emit = Instant::now();
        let debounce_duration = Duration::from_millis(500);

        // Simple polling-based watcher for .git directory
        // Check for modifications every 500ms
        loop {
            std::thread::sleep(Duration::from_millis(500));

            // Check if HEAD, index, or refs changed
            let head_path = git_dir.join("HEAD");
            let index_path = git_dir.join("index");

            let should_emit = if let (Ok(head_meta), Ok(index_meta)) = (
                std::fs::metadata(&head_path),
                std::fs::metadata(&index_path),
            ) {
                // Check if modified recently (within last second)
                if let (Ok(head_modified), Ok(index_modified)) =
                    (head_meta.modified(), index_meta.modified())
                {
                    let now = std::time::SystemTime::now();
                    let one_sec = Duration::from_secs(1);

                    now.duration_since(head_modified)
                        .map(|d| d < one_sec)
                        .unwrap_or(false)
                        || now
                            .duration_since(index_modified)
                            .map(|d| d < one_sec)
                            .unwrap_or(false)
                } else {
                    false
                }
            } else {
                false
            };

            if should_emit && last_emit.elapsed() > debounce_duration {
                if let Err(e) = app_handle.emit("git:repository-changed", &path_clone) {
                    warn!("Failed to emit git:repository-changed event: {}", e);
                }
                last_emit = Instant::now();
            }
        }
    });

    info!("Started git watcher {} for {}", watch_id_clone, path);
    Ok(watch_id)
}

fn git_get_refs_sync(path: &str) -> Result<std::collections::HashMap<String, Vec<String>>, String> {
    let repo = find_repo(path)?;
    let mut refs_map: std::collections::HashMap<String, Vec<String>> =
        std::collections::HashMap::new();

    // Get HEAD ref
    if let Ok(head) = repo.head() {
        if let Some(target) = head.target() {
            let sha = target.to_string();
            refs_map
                .entry(sha)
                .or_insert_with(Vec::new)
                .push("HEAD".to_string());
        }
    }

    // Get all references (branches and tags)
    let references = repo
        .references()
        .map_err(|e| format!("Failed to get references: {}", e))?;

    for reference_result in references {
        let reference = match reference_result {
            Ok(r) => r,
            Err(_) => continue,
        };

        // Get the target commit (resolve if symbolic)
        let target = if reference.is_branch() || reference.is_remote() {
            reference.target()
        } else if reference.is_tag() {
            // For tags, try to peel to commit
            reference
                .peel_to_commit()
                .ok()
                .map(|c| c.id())
                .or_else(|| reference.target())
        } else {
            reference.target()
        };

        if let Some(oid) = target {
            let sha = oid.to_string();
            let ref_name = reference.name().unwrap_or("").to_string();

            // Skip HEAD (already added)
            if ref_name == "HEAD" {
                continue;
            }

            // Format ref name for display
            let display_name = if ref_name.starts_with("refs/heads/") {
                ref_name.strip_prefix("refs/heads/").unwrap().to_string()
            } else if ref_name.starts_with("refs/remotes/") {
                ref_name.strip_prefix("refs/remotes/").unwrap().to_string()
            } else if ref_name.starts_with("refs/tags/") {
                format!("tag: {}", ref_name.strip_prefix("refs/tags/").unwrap())
            } else {
                ref_name
            };

            refs_map
                .entry(sha)
                .or_insert_with(Vec::new)
                .push(display_name);
        }
    }

    Ok(refs_map)
}

#[tauri::command]
pub async fn git_get_refs(
    path: String,
) -> Result<std::collections::HashMap<String, Vec<String>>, String> {
    tokio::task::spawn_blocking(move || git_get_refs_sync(&path))
        .await
        .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub async fn git_stage(path: String, file_path: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo = find_repo(&path)?;
        let mut index = repo
            .index()
            .map_err(|e| format!("Failed to get index: {}", e))?;

        index
            .add_path(Path::new(&file_path))
            .map_err(|e| format!("Failed to stage file: {}", e))?;

        index
            .write()
            .map_err(|e| format!("Failed to write index: {}", e))?;

        info!("Staged file: {}", file_path);
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub async fn git_unstage(path: String, file_path: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo = find_repo(&path)?;

        let head = repo
            .head()
            .map_err(|e| format!("Failed to get HEAD: {}", e))?;
        let head_commit = head
            .peel_to_commit()
            .map_err(|e| format!("Failed to get HEAD commit: {}", e))?;

        repo.reset_default(Some(&head_commit.into_object()), [Path::new(&file_path)])
            .map_err(|e| format!("Failed to unstage file: {}", e))?;

        info!("Unstaged file: {}", file_path);
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub async fn git_stage_all(path: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo = find_repo(&path)?;
        let mut index = repo
            .index()
            .map_err(|e| format!("Failed to get index: {}", e))?;

        index
            .add_all(["*"].iter(), git2::IndexAddOption::DEFAULT, None)
            .map_err(|e| format!("Failed to stage all files: {}", e))?;

        index
            .write()
            .map_err(|e| format!("Failed to write index: {}", e))?;

        info!("Staged all files");
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub async fn git_unstage_all(path: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo = find_repo(&path)?;

        let head = repo
            .head()
            .map_err(|e| format!("Failed to get HEAD: {}", e))?;
        let head_commit = head
            .peel_to_commit()
            .map_err(|e| format!("Failed to get HEAD commit: {}", e))?;

        repo.reset(&head_commit.into_object(), git2::ResetType::Mixed, None)
            .map_err(|e| format!("Failed to unstage all files: {}", e))?;

        info!("Unstaged all files");
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub async fn git_commit(
    path: String,
    message: String,
    sign: Option<bool>,
) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        let repo = find_repo(&path)?;

        // If signing is requested, use git CLI for GPG support (libgit2 GPG support is limited)
        if sign.unwrap_or(false) {
            let workdir = repo
                .workdir()
                .ok_or("Repository has no working directory")?;

            let output = git_command_with_timeout(&["commit", "-S", "-m", &message], workdir)?;

            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr);
                return Err(format!("Failed to create signed commit: {}", stderr));
            }

            // Get the new commit hash
            let head = repo
                .head()
                .map_err(|e| format!("Failed to get HEAD after commit: {}", e))?;
            let commit = head
                .peel_to_commit()
                .map_err(|e| format!("Failed to get commit: {}", e))?;

            info!("Created signed commit: {}", commit.id());
            return Ok(commit.id().to_string());
        }

        // Regular commit without signing
        let mut index = repo
            .index()
            .map_err(|e| format!("Failed to get index: {}", e))?;

        let tree_oid = index
            .write_tree()
            .map_err(|e| format!("Failed to write tree: {}", e))?;

        let tree = repo
            .find_tree(tree_oid)
            .map_err(|e| format!("Failed to find tree: {}", e))?;

        let signature = repo
            .signature()
            .map_err(|e| format!("Failed to get signature: {}", e))?;

        let parent = repo.head().ok().and_then(|h| h.peel_to_commit().ok());

        let parents: Vec<&git2::Commit> = parent.iter().collect();

        let oid = repo
            .commit(
                Some("HEAD"),
                &signature,
                &signature,
                &message,
                &tree,
                &parents,
            )
            .map_err(|e| format!("Failed to commit: {}", e))?;

        info!("Created commit: {}", oid);
        Ok(oid.to_string())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Check if GPG signing is configured for the repository
#[tauri::command]
pub async fn git_is_gpg_configured(path: String) -> Result<bool, String> {
    tokio::task::spawn_blocking(move || {
        let repo = find_repo(&path)?;
        let workdir = repo
            .workdir()
            .ok_or("Repository has no working directory")?;

        // Check for user.signingkey in git config
        let output = git_command_with_timeout(&["config", "user.signingkey"], workdir)?;

        // GPG is configured if the command succeeds and returns a non-empty value
        Ok(output.status.success() && !output.stdout.is_empty())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub async fn git_discard(path: String, file_path: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo = find_repo(&path)?;

        let mut checkout_opts = git2::build::CheckoutBuilder::new();
        checkout_opts.path(&file_path);
        checkout_opts.force();

        repo.checkout_head(Some(&mut checkout_opts))
            .map_err(|e| format!("Failed to discard changes: {}", e))?;

        info!("Discarded changes to: {}", file_path);
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub async fn git_diff(path: String, file_path: Option<String>) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        let repo = find_repo(&path)?;

        let mut diff_opts = git2::DiffOptions::new();
        if let Some(ref fp) = file_path {
            diff_opts.pathspec(fp);
        }

        let diff = repo
            .diff_index_to_workdir(None, Some(&mut diff_opts))
            .map_err(|e| format!("Failed to get diff: {}", e))?;

        let mut diff_text = String::new();
        diff.print(git2::DiffFormat::Patch, |_delta, _hunk, line| {
            let prefix = match line.origin() {
                '+' => "+",
                '-' => "-",
                ' ' => " ",
                '>' => ">",
                '<' => "<",
                'H' => "",
                _ => "",
            };
            if let Ok(content) = std::str::from_utf8(line.content()) {
                diff_text.push_str(prefix);
                diff_text.push_str(content);
            }
            true
        })
        .map_err(|e| format!("Failed to format diff: {}", e))?;

        Ok(diff_text)
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

// ============================================================================
// Stash Commands
// ============================================================================

/// Stash entry with enhanced metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StashEntry {
    pub index: u32,
    pub message: String,
    pub date: String,
    pub branch: Option<String>,
}

/// List all stashes in the repository
#[tauri::command]
pub async fn git_stash_list(path: String) -> Result<Vec<StashEntry>, String> {
    tokio::task::spawn_blocking(move || {
        let mut repo = find_repo(&path)?;

        // First pass: collect basic info (cannot access repo inside closure)
        let mut stash_info: Vec<(usize, String, git2::Oid)> = Vec::new();

        let _ = repo.stash_foreach(|index, message, oid| {
            stash_info.push((index, message.to_string(), *oid));
            true
        });

        // Second pass: enrich with date info
        let stashes = stash_info
            .into_iter()
            .map(|(index, message, oid)| {
                // Try to get the stash commit for date information
                let date = repo
                    .find_commit(oid)
                    .ok()
                    .map(|commit| {
                        let time = commit.time();
                        let secs = time.seconds();
                        // Format as ISO 8601
                        chrono::DateTime::from_timestamp(secs, 0)
                            .map(|dt| dt.format("%Y-%m-%dT%H:%M:%SZ").to_string())
                            .unwrap_or_else(|| secs.to_string())
                    })
                    .unwrap_or_default();

                // Parse branch from stash message (format: "WIP on branch: message" or "On branch: message")
                let branch = parse_stash_branch(&message);

                StashEntry {
                    index: index as u32,
                    message,
                    date,
                    branch,
                }
            })
            .collect();

        Ok(stashes)
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Parse branch name from stash message
fn parse_stash_branch(message: &str) -> Option<String> {
    // Common formats:
    // "WIP on branch-name: commit message"
    // "On branch-name: commit message"
    if let Some(rest) = message
        .strip_prefix("WIP on ")
        .or_else(|| message.strip_prefix("On "))
    {
        if let Some(colon_pos) = rest.find(':') {
            return Some(rest[..colon_pos].to_string());
        }
    }
    None
}

/// Create a new stash
#[tauri::command]
pub async fn git_stash_create(
    path: String,
    message: Option<String>,
    include_untracked: bool,
) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let mut repo = find_repo(&path)?;

        let signature = repo
            .signature()
            .map_err(|e| format!("Failed to get signature: {}", e))?;

        let mut flags = StashFlags::DEFAULT;
        if include_untracked {
            flags |= StashFlags::INCLUDE_UNTRACKED;
        }

        let stash_message = message.as_deref();

        repo.stash_save(&signature, stash_message.unwrap_or(""), Some(flags))
            .map_err(|e| format!("Failed to create stash: {}", e))?;

        info!("Created stash: {:?}", stash_message);
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Apply a stash by index (keeps stash in list)
#[tauri::command]
pub async fn git_stash_apply(path: String, index: u32) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let mut repo = find_repo(&path)?;

        let mut checkout_opts = CheckoutBuilder::new();
        checkout_opts.safe();

        let mut apply_opts = StashApplyOptions::new();
        apply_opts.checkout_options(checkout_opts);

        repo.stash_apply(index as usize, Some(&mut apply_opts))
            .map_err(|e| format!("Failed to apply stash: {}", e))?;

        info!("Applied stash@{{{}}}", index);
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Pop a stash by index (applies and removes from list)
#[tauri::command]
pub async fn git_stash_pop(path: String, index: u32) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let mut repo = find_repo(&path)?;

        let mut checkout_opts = CheckoutBuilder::new();
        checkout_opts.safe();

        let mut apply_opts = StashApplyOptions::new();
        apply_opts.checkout_options(checkout_opts);

        repo.stash_pop(index as usize, Some(&mut apply_opts))
            .map_err(|e| format!("Failed to pop stash: {}", e))?;

        info!("Popped stash@{{{}}}", index);
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Drop/delete a stash by index
#[tauri::command]
pub async fn git_stash_drop(path: String, index: u32) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let mut repo = find_repo(&path)?;

        repo.stash_drop(index as usize)
            .map_err(|e| format!("Failed to drop stash: {}", e))?;

        info!("Dropped stash@{{{}}}", index);
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

// ============================================================================
// Hunk Staging Commands
// ============================================================================

/// Data structure to hold hunk information extracted from diff
struct HunkData {
    header: String,
    old_start: u32,
    old_lines: u32,
    new_start: u32,
    new_lines: u32,
    lines: Vec<(char, String)>, // (origin, content)
}

/// Stage a single hunk from a file
/// Uses git CLI for hunk staging since git2 doesn't have direct hunk-level staging
#[tauri::command]
pub async fn git_stage_hunk(path: String, file: String, hunk_index: u32) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo = find_repo(&path)?;
        let workdir = repo
            .workdir()
            .ok_or("Repository has no working directory")?;

        // Get the diff for the file
        let mut diff_opts = git2::DiffOptions::new();
        diff_opts.pathspec(&file);

        let diff = repo
            .diff_index_to_workdir(None, Some(&mut diff_opts))
            .map_err(|e| format!("Failed to get diff: {}", e))?;

        // Collect hunks using RefCell for interior mutability (needed by diff.foreach callbacks)
        use std::cell::RefCell;
        let hunks: RefCell<Vec<HunkData>> = RefCell::new(Vec::new());
        let current_hunk: RefCell<Option<HunkData>> = RefCell::new(None);

        diff.foreach(
            &mut |_, _| true,
            None,
            Some(&mut |_delta, hunk| {
                let mut cur = current_hunk.borrow_mut();
                if let Some(h) = cur.take() {
                    hunks.borrow_mut().push(h);
                }
                *cur = Some(HunkData {
                    header: String::from_utf8_lossy(hunk.header()).to_string(),
                    old_start: hunk.old_start(),
                    old_lines: hunk.old_lines(),
                    new_start: hunk.new_start(),
                    new_lines: hunk.new_lines(),
                    lines: Vec::new(),
                });
                true
            }),
            Some(&mut |_delta, _hunk, line| {
                if let Some(ref mut h) = *current_hunk.borrow_mut() {
                    h.lines.push((
                        line.origin(),
                        String::from_utf8_lossy(line.content()).to_string(),
                    ));
                }
                true
            }),
        )
        .map_err(|e| format!("Failed to iterate diff: {}", e))?;

        // Don't forget the last hunk
        if let Some(h) = current_hunk.borrow_mut().take() {
            hunks.borrow_mut().push(h);
        }

        let hunks = hunks.into_inner();

        if hunk_index as usize >= hunks.len() {
            return Err(format!(
                "Hunk index {} out of range (file has {} hunks)",
                hunk_index,
                hunks.len()
            ));
        }

        // Generate a patch for just this hunk
        let hunk = &hunks[hunk_index as usize];
        let patch = generate_hunk_patch_from_data(&file, hunk);

        // Apply the patch to the index using git apply with timeout
        let result = git_command_with_timeout_stdin(
            &["apply", "--cached", "--unidiff-zero", "-"],
            workdir,
            patch.as_bytes(),
        )?;

        if !result.status.success() {
            let stderr = String::from_utf8_lossy(&result.stderr);
            return Err(format!("Failed to stage hunk: {}", stderr));
        }

        info!("Staged hunk {} of file: {}", hunk_index, file);
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Unstage a single hunk from a file
/// Uses git CLI for hunk unstaging
#[tauri::command]
pub async fn git_unstage_hunk(path: String, file: String, hunk_index: u32) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo = find_repo(&path)?;
        let workdir = repo
            .workdir()
            .ok_or("Repository has no working directory")?;

        // Get the staged diff for the file (HEAD to index)
        let head = repo
            .head()
            .map_err(|e| format!("Failed to get HEAD: {}", e))?;
        let head_tree = head
            .peel_to_tree()
            .map_err(|e| format!("Failed to get HEAD tree: {}", e))?;

        let mut diff_opts = git2::DiffOptions::new();
        diff_opts.pathspec(&file);

        let diff = repo
            .diff_tree_to_index(Some(&head_tree), None, Some(&mut diff_opts))
            .map_err(|e| format!("Failed to get staged diff: {}", e))?;

        // Collect hunks using RefCell for interior mutability (needed by diff.foreach callbacks)
        use std::cell::RefCell;
        let hunks: RefCell<Vec<HunkData>> = RefCell::new(Vec::new());
        let current_hunk: RefCell<Option<HunkData>> = RefCell::new(None);

        diff.foreach(
            &mut |_, _| true,
            None,
            Some(&mut |_delta, hunk| {
                let mut cur = current_hunk.borrow_mut();
                if let Some(h) = cur.take() {
                    hunks.borrow_mut().push(h);
                }
                *cur = Some(HunkData {
                    header: String::from_utf8_lossy(hunk.header()).to_string(),
                    old_start: hunk.old_start(),
                    old_lines: hunk.old_lines(),
                    new_start: hunk.new_start(),
                    new_lines: hunk.new_lines(),
                    lines: Vec::new(),
                });
                true
            }),
            Some(&mut |_delta, _hunk, line| {
                if let Some(ref mut h) = *current_hunk.borrow_mut() {
                    h.lines.push((
                        line.origin(),
                        String::from_utf8_lossy(line.content()).to_string(),
                    ));
                }
                true
            }),
        )
        .map_err(|e| format!("Failed to iterate diff: {}", e))?;

        // Don't forget the last hunk
        if let Some(h) = current_hunk.borrow_mut().take() {
            hunks.borrow_mut().push(h);
        }

        let hunks = hunks.into_inner();

        if hunk_index as usize >= hunks.len() {
            return Err(format!(
                "Hunk index {} out of range (file has {} hunks)",
                hunk_index,
                hunks.len()
            ));
        }

        // Generate a reverse patch for just this hunk
        let hunk = &hunks[hunk_index as usize];
        let patch = generate_reverse_hunk_patch_from_data(&file, hunk);

        // Apply the reverse patch to the index using git apply with timeout
        let result = git_command_with_timeout_stdin(
            &["apply", "--cached", "--unidiff-zero", "-"],
            workdir,
            patch.as_bytes(),
        )?;

        if !result.status.success() {
            let stderr = String::from_utf8_lossy(&result.stderr);
            return Err(format!("Failed to unstage hunk: {}", stderr));
        }

        info!("Unstaged hunk {} of file: {}", hunk_index, file);
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Generate a patch for a single hunk from extracted data
fn generate_hunk_patch_from_data(file: &str, hunk: &HunkData) -> String {
    let mut patch = String::new();

    // Diff header
    patch.push_str(&format!("--- a/{}\n", file));
    patch.push_str(&format!("+++ b/{}\n", file));

    // Hunk header
    patch.push_str(&hunk.header);

    // Hunk lines
    for (origin, content) in &hunk.lines {
        match origin {
            '+' | '-' | ' ' => {
                patch.push(*origin);
                patch.push_str(content);
            }
            '>' | '<' => {
                // Context markers, skip
            }
            _ => {
                patch.push_str(content);
            }
        }
    }

    // Ensure patch ends with newline
    if !patch.ends_with('\n') {
        patch.push('\n');
    }

    patch
}

/// Generate a reverse patch for a single hunk (for unstaging)
fn generate_reverse_hunk_patch_from_data(file: &str, hunk: &HunkData) -> String {
    let mut patch = String::new();

    // Diff header (reversed)
    patch.push_str(&format!("--- a/{}\n", file));
    patch.push_str(&format!("+++ b/{}\n", file));

    // Calculate reversed hunk header
    // Original: @@ -old_start,old_lines +new_start,new_lines @@
    // Reversed: @@ -new_start,new_lines +old_start,old_lines @@
    let header = format!(
        "@@ -{},{} +{},{} @@\n",
        hunk.new_start, hunk.new_lines, hunk.old_start, hunk.old_lines
    );
    patch.push_str(&header);

    // Hunk lines (reversed: + becomes -, - becomes +)
    for (origin, content) in &hunk.lines {
        match origin {
            '+' => {
                patch.push('-');
                patch.push_str(content);
            }
            '-' => {
                patch.push('+');
                patch.push_str(content);
            }
            ' ' => {
                patch.push(' ');
                patch.push_str(content);
            }
            _ => {}
        }
    }

    // Ensure patch ends with newline
    if !patch.ends_with('\n') {
        patch.push('\n');
    }

    patch
}

// ============================================================================
// Git Bisect Types
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BisectStatus {
    pub in_progress: bool,
    pub current_commit: Option<String>,
    pub good_commits: Vec<String>,
    pub bad_commits: Vec<String>,
    pub remaining_steps: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BisectResult {
    pub current_commit: String,
    pub remaining_steps: u32,
    pub found_culprit: bool,
    pub culprit_commit: Option<String>,
}

// ============================================================================
// Git Bisect Helper Functions
// ============================================================================

/// Get the root directory of a git repository
fn get_repo_root(path: &str) -> Result<String, String> {
    let repo = find_repo(path)?;
    repo.workdir()
        .map(|p| p.to_string_lossy().to_string())
        .ok_or_else(|| "Could not determine repository root".to_string())
}

/// Parse git bisect log output to extract good/bad commits
fn parse_bisect_log(output: &str) -> (Vec<String>, Vec<String>) {
    let mut good_commits = Vec::new();
    let mut bad_commits = Vec::new();

    for line in output.lines() {
        let line = line.trim();
        if line.starts_with("# good:") {
            // Format: "# good: [<commit>] <message>"
            if let Some(rest) = line.strip_prefix("# good:") {
                let rest = rest.trim();
                if rest.starts_with('[') {
                    if let Some(end) = rest.find(']') {
                        let commit = rest[1..end].to_string();
                        if !commit.is_empty() {
                            good_commits.push(commit);
                        }
                    }
                }
            }
        } else if line.starts_with("# bad:") {
            // Format: "# bad: [<commit>] <message>"
            if let Some(rest) = line.strip_prefix("# bad:") {
                let rest = rest.trim();
                if rest.starts_with('[') {
                    if let Some(end) = rest.find(']') {
                        let commit = rest[1..end].to_string();
                        if !commit.is_empty() {
                            bad_commits.push(commit);
                        }
                    }
                }
            }
        } else if line.starts_with("git bisect good ") {
            if let Some(commit) = line.strip_prefix("git bisect good ") {
                good_commits.push(commit.trim().to_string());
            }
        } else if line.starts_with("git bisect bad ") {
            if let Some(commit) = line.strip_prefix("git bisect bad ") {
                bad_commits.push(commit.trim().to_string());
            }
        }
    }

    (good_commits, bad_commits)
}

/// Estimate remaining bisect steps from git output
fn parse_remaining_steps(output: &str) -> u32 {
    // Look for pattern like "Bisecting: X revisions left to test after this (roughly Y steps)"
    for line in output.lines() {
        if line.contains("roughly") && line.contains("step") {
            // Extract the number before "steps"
            let parts: Vec<&str> = line.split_whitespace().collect();
            for (i, part) in parts.iter().enumerate() {
                if *part == "roughly" && i + 1 < parts.len() {
                    if let Ok(steps) = parts[i + 1].parse::<u32>() {
                        return steps;
                    }
                }
            }
        }
    }
    0
}

/// Check if bisect found the culprit from output
fn parse_culprit(output: &str) -> Option<String> {
    // Look for pattern indicating first bad commit found
    // "abc123... is the first bad commit"
    for line in output.lines() {
        if line.contains("is the first bad commit") {
            let words: Vec<&str> = line.split_whitespace().collect();
            if !words.is_empty() {
                let sha = words[0].trim_end_matches("...");
                if sha.len() >= 7 && sha.chars().all(|c| c.is_ascii_hexdigit()) {
                    return Some(sha.to_string());
                }
            }
        }
    }
    None
}

// ============================================================================
// Git Bisect Commands
// ============================================================================

#[tauri::command]
pub async fn git_bisect_status(path: String) -> Result<BisectStatus, String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;

        // Check if bisect is in progress by checking for .git/BISECT_LOG
        let bisect_log_path = Path::new(&repo_root).join(".git").join("BISECT_LOG");
        let in_progress = bisect_log_path.exists();

        if !in_progress {
            return Ok(BisectStatus {
                in_progress: false,
                current_commit: None,
                good_commits: Vec::new(),
                bad_commits: Vec::new(),
                remaining_steps: 0,
            });
        }

        // Get current HEAD
        let repo_root_path = Path::new(&repo_root);
        let current_output = git_command_with_timeout(&["rev-parse", "HEAD"], repo_root_path);

        let current_commit = if let Ok(output) = current_output {
            if output.status.success() {
                Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
            } else {
                None
            }
        } else {
            None
        };

        // Get bisect log to find good/bad commits
        let log_output = git_command_with_timeout(&["bisect", "log"], repo_root_path)?;

        let log_text = String::from_utf8_lossy(&log_output.stdout);
        let (good_commits, bad_commits) = parse_bisect_log(&log_text);

        // Try to get remaining steps by visualizing
        let viz_output =
            git_command_with_timeout(&["bisect", "visualize", "--oneline"], repo_root_path);

        let remaining_steps = if let Ok(output) = viz_output {
            if output.status.success() {
                let line_count = String::from_utf8_lossy(&output.stdout).lines().count();
                // Approximate steps as log2 of remaining commits
                if line_count > 0 {
                    ((line_count as f64).log2().ceil() as u32).max(1)
                } else {
                    0
                }
            } else {
                0
            }
        } else {
            0
        };

        Ok(BisectStatus {
            in_progress,
            current_commit,
            good_commits,
            bad_commits,
            remaining_steps,
        })
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub async fn git_bisect_start(
    path: String,
    bad: String,
    good: String,
) -> Result<BisectResult, String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);

        info!("Starting git bisect with bad={}, good={}", bad, good);

        // Start bisect with bad and good commits
        let output = git_command_with_timeout(&["bisect", "start", &bad, &good], repo_root_path)?;

        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);

        if !output.status.success() {
            error!("Git bisect start failed: {}", stderr);
            return Err(format!("Git bisect start failed: {}", stderr));
        }

        let combined = format!("{}\n{}", stdout, stderr);

        // Check if culprit was immediately found
        if let Some(culprit) = parse_culprit(&combined) {
            info!("Bisect immediately found culprit: {}", culprit);
            return Ok(BisectResult {
                current_commit: culprit.clone(),
                remaining_steps: 0,
                found_culprit: true,
                culprit_commit: Some(culprit),
            });
        }

        // Get current commit after bisect start
        let head_output = git_command_with_timeout(&["rev-parse", "HEAD"], repo_root_path)?;

        let current_commit = String::from_utf8_lossy(&head_output.stdout)
            .trim()
            .to_string();
        let remaining_steps = parse_remaining_steps(&combined);

        info!(
            "Bisect started, current commit: {}, remaining steps: ~{}",
            current_commit, remaining_steps
        );

        Ok(BisectResult {
            current_commit,
            remaining_steps,
            found_culprit: false,
            culprit_commit: None,
        })
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub async fn git_bisect_mark(path: String, mark: String) -> Result<BisectResult, String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);

        // Validate mark
        let mark_cmd = match mark.as_str() {
            "good" => "good",
            "bad" => "bad",
            "skip" => "skip",
            _ => {
                return Err(format!(
                    "Invalid mark: {}. Must be 'good', 'bad', or 'skip'",
                    mark
                ));
            }
        };

        info!("Marking current commit as {}", mark_cmd);

        let output = git_command_with_timeout(&["bisect", mark_cmd], repo_root_path)?;

        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);

        if !output.status.success() {
            error!("Git bisect {} failed: {}", mark_cmd, stderr);
            return Err(format!("Git bisect {} failed: {}", mark_cmd, stderr));
        }

        let combined = format!("{}\n{}", stdout, stderr);

        // Check if culprit was found
        if let Some(culprit) = parse_culprit(&combined) {
            info!("Bisect found culprit: {}", culprit);
            return Ok(BisectResult {
                current_commit: culprit.clone(),
                remaining_steps: 0,
                found_culprit: true,
                culprit_commit: Some(culprit),
            });
        }

        // Get current commit after mark
        let head_output = git_command_with_timeout(&["rev-parse", "HEAD"], repo_root_path)?;

        let current_commit = String::from_utf8_lossy(&head_output.stdout)
            .trim()
            .to_string();
        let remaining_steps = parse_remaining_steps(&combined);

        info!(
            "Bisect marked, moved to commit: {}, remaining steps: ~{}",
            current_commit, remaining_steps
        );

        Ok(BisectResult {
            current_commit,
            remaining_steps,
            found_culprit: false,
            culprit_commit: None,
        })
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
pub async fn git_bisect_reset(path: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);

        info!("Resetting git bisect");

        let output = git_command_with_timeout(&["bisect", "reset"], repo_root_path)?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            error!("Git bisect reset failed: {}", stderr);
            return Err(format!("Git bisect reset failed: {}", stderr));
        }

        info!("Bisect reset complete");
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

// ============================================================================
// Cherry-pick Commands
// ============================================================================

/// Get files changed in a specific commit
#[tauri::command]
pub async fn git_commit_files(path: String, hash: String) -> Result<Vec<CommitFile>, String> {
    tokio::task::spawn_blocking(move || {
        let repo = find_repo(&path)?;

        let oid = Oid::from_str(&hash).map_err(|e| format!("Invalid commit hash: {}", e))?;

        let commit = repo
            .find_commit(oid)
            .map_err(|e| format!("Failed to find commit: {}", e))?;

        let commit_tree = commit
            .tree()
            .map_err(|e| format!("Failed to get commit tree: {}", e))?;

        // Get parent tree (or empty tree for first commit)
        let parent_tree = if commit.parent_count() > 0 {
            Some(
                commit
                    .parent(0)
                    .map_err(|e| format!("Failed to get parent: {}", e))?
                    .tree()
                    .map_err(|e| format!("Failed to get parent tree: {}", e))?,
            )
        } else {
            None
        };

        let diff = repo
            .diff_tree_to_tree(parent_tree.as_ref(), Some(&commit_tree), None)
            .map_err(|e| format!("Failed to get diff: {}", e))?;

        let mut files = Vec::new();

        for delta in diff.deltas() {
            let file_path = delta
                .new_file()
                .path()
                .or_else(|| delta.old_file().path())
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default();

            let status = match delta.status() {
                git2::Delta::Added => "added",
                git2::Delta::Deleted => "deleted",
                git2::Delta::Modified => "modified",
                git2::Delta::Renamed => "renamed",
                git2::Delta::Copied => "copied",
                _ => "modified",
            }
            .to_string();

            // Get line stats using git CLI since git2 doesn't provide them easily
            let (additions, deletions) = get_file_stats_for_commit(&path, &hash, &file_path);

            files.push(CommitFile {
                path: file_path,
                status,
                additions,
                deletions,
            });
        }

        Ok(files)
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Get line addition/deletion stats for a file in a commit using git CLI
fn get_file_stats_for_commit(repo_path: &str, hash: &str, file_path: &str) -> (u32, u32) {
    let parent_hash = format!("{}^", hash);
    let output = git_command_with_timeout(
        &["diff", "--numstat", &parent_hash, hash, "--", file_path],
        Path::new(repo_path),
    );

    match output {
        Ok(output) if output.status.success() => {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let parts: Vec<&str> = stdout.trim().split_whitespace().collect();
            if parts.len() >= 2 {
                let additions = parts[0].parse().unwrap_or(0);
                let deletions = parts[1].parse().unwrap_or(0);
                return (additions, deletions);
            }
        }
        _ => {}
    }
    (0, 0)
}

/// Check the current cherry-pick status
#[tauri::command]
pub async fn git_cherry_pick_status(path: String) -> Result<CherryPickStatus, String> {
    tokio::task::spawn_blocking(move || {
        let repo = find_repo(&path)?;

        let state = repo.state();
        let in_progress =
            state == RepositoryState::CherryPick || state == RepositoryState::CherryPickSequence;

        let mut has_conflicts = false;
        let mut current_commit: Option<String> = None;

        if in_progress {
            // Check for conflicts
            let mut opts = StatusOptions::new();
            opts.include_untracked(false);

            if let Ok(statuses) = repo.statuses(Some(&mut opts)) {
                for entry in statuses.iter() {
                    if entry.status().is_conflicted() {
                        has_conflicts = true;
                        break;
                    }
                }
            }

            // Try to get the current cherry-pick commit from CHERRY_PICK_HEAD
            let git_dir = repo.path();
            let cherry_pick_head = git_dir.join("CHERRY_PICK_HEAD");
            if cherry_pick_head.exists() {
                if let Ok(content) = std::fs::read_to_string(&cherry_pick_head) {
                    current_commit = Some(content.trim().to_string());
                }
            }
        }

        Ok(CherryPickStatus {
            in_progress,
            current_commit,
            has_conflicts,
        })
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Start a cherry-pick operation for one or more commits
#[tauri::command]
pub async fn git_cherry_pick_start(path: String, commits: Vec<String>) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        if commits.is_empty() {
            return Err("No commits provided for cherry-pick".to_string());
        }

        info!("Starting cherry-pick of {} commits", commits.len());

        // Use git CLI for cherry-pick as git2 doesn't support it well
        let mut args: Vec<&str> = vec!["cherry-pick"];
        let commits_refs: Vec<&str> = commits.iter().map(|s| s.as_str()).collect();
        args.extend(commits_refs);

        let output = git_command_with_timeout(&args, Path::new(&path))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            // Check if it's a conflict (which is expected and not an error)
            if stderr.contains("CONFLICT") || stderr.contains("conflict") {
                info!("Cherry-pick has conflicts, waiting for resolution");
                return Ok(());
            }
            return Err(format!("Cherry-pick failed: {}", stderr));
        }

        info!("Cherry-pick completed successfully");
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Continue the cherry-pick operation after resolving conflicts
#[tauri::command]
pub async fn git_cherry_pick_continue(path: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        info!("Continuing cherry-pick");

        let output = git_command_with_timeout(&["cherry-pick", "--continue"], Path::new(&path))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            // Check if there are still conflicts
            if stderr.contains("CONFLICT") || stderr.contains("conflict") {
                return Err(
                    "Conflicts still exist. Please resolve all conflicts before continuing."
                        .to_string(),
                );
            }
            // Check if nothing to commit (conflicts resolved but not staged)
            if stderr.contains("nothing to commit") || stderr.contains("no changes added") {
                return Err(
                    "No changes staged. Please stage resolved files before continuing.".to_string(),
                );
            }
            return Err(format!("Failed to continue cherry-pick: {}", stderr));
        }

        info!("Cherry-pick continue successful");
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Skip the current commit during cherry-pick
#[tauri::command]
pub async fn git_cherry_pick_skip(path: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        info!("Skipping current cherry-pick commit");

        let output = git_command_with_timeout(&["cherry-pick", "--skip"], Path::new(&path))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Failed to skip cherry-pick: {}", stderr));
        }

        info!("Cherry-pick skip successful");
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Abort the current cherry-pick operation
#[tauri::command]
pub async fn git_cherry_pick_abort(path: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        info!("Aborting cherry-pick");

        let output = git_command_with_timeout(&["cherry-pick", "--abort"], Path::new(&path))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Failed to abort cherry-pick: {}", stderr));
        }

        info!("Cherry-pick aborted successfully");
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}
// ============================================================================
// Rebase Commands
// ============================================================================

/// Get commits that would be rebased when rebasing onto a target
#[tauri::command]
pub async fn git_rebase_commits(path: String, onto: String) -> Result<Vec<RebaseCommit>, String> {
    tokio::task::spawn_blocking(move || {
        let repo = find_repo(&path)?;

        // Parse the 'onto' reference - could be HEAD~N, branch name, or commit hash
        let onto_oid = if onto.starts_with("HEAD~") {
            // Parse HEAD~N syntax
            let n: usize = onto
                .trim_start_matches("HEAD~")
                .parse()
                .map_err(|_| format!("Invalid HEAD~N syntax: {}", onto))?;

            let head = repo
                .head()
                .map_err(|e| format!("Failed to get HEAD: {}", e))?;
            let head_commit = head
                .peel_to_commit()
                .map_err(|e| format!("Failed to get HEAD commit: {}", e))?;

            // Walk back N commits
            let mut current = head_commit;
            for _ in 0..n {
                if current.parent_count() == 0 {
                    return Err(format!("Cannot go back {} commits, not enough history", n));
                }
                current = current
                    .parent(0)
                    .map_err(|e| format!("Failed to get parent commit: {}", e))?;
            }
            current.id()
        } else {
            // Try as branch name first, then as commit hash
            repo.revparse_single(&onto)
                .map_err(|e| format!("Failed to resolve '{}': {}", onto, e))?
                .id()
        };

        // Get HEAD commit
        let head = repo
            .head()
            .map_err(|e| format!("Failed to get HEAD: {}", e))?;
        let head_oid = head
            .target()
            .ok_or_else(|| "HEAD has no target".to_string())?;

        // Get commits between onto and HEAD
        let mut revwalk = repo
            .revwalk()
            .map_err(|e| format!("Failed to create revwalk: {}", e))?;

        revwalk
            .push(head_oid)
            .map_err(|e| format!("Failed to push HEAD to revwalk: {}", e))?;
        revwalk
            .hide(onto_oid)
            .map_err(|e| format!("Failed to hide onto commit: {}", e))?;

        let mut commits = Vec::new();

        for oid_result in revwalk {
            let oid = oid_result.map_err(|e| format!("Revwalk error: {}", e))?;
            let commit = repo
                .find_commit(oid)
                .map_err(|e| format!("Failed to find commit: {}", e))?;

            let hash = oid.to_string();
            let short_hash = hash[..7.min(hash.len())].to_string();
            let message = commit.message().unwrap_or("").to_string();
            let author = commit.author();
            let date = chrono::DateTime::from_timestamp(commit.time().seconds(), 0)
                .map(|dt| dt.to_rfc3339())
                .unwrap_or_default();

            commits.push(RebaseCommit {
                hash,
                short_hash,
                message,
                author: author.name().unwrap_or("").to_string(),
                date,
            });
        }

        // Reverse to get chronological order (oldest first)
        commits.reverse();

        Ok(commits)
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Check if a rebase is currently in progress and get its status
#[tauri::command]
pub async fn git_rebase_status(path: String) -> Result<RebaseStatus, String> {
    tokio::task::spawn_blocking(move || git_rebase_status_sync(&path))
        .await
        .map_err(|e| format!("Task join error: {}", e))?
}

fn git_rebase_status_sync(path: &str) -> Result<RebaseStatus, String> {
    let repo = find_repo(path)?;

    let state = repo.state();
    let in_progress = matches!(
        state,
        RepositoryState::Rebase | RepositoryState::RebaseInteractive | RepositoryState::RebaseMerge
    );

    if !in_progress {
        return Ok(RebaseStatus {
            in_progress: false,
            current_commit: None,
            remaining: 0,
            total: 0,
            has_conflicts: false,
            conflict_files: Vec::new(),
            paused_commit: None,
        });
    }

    // Check for conflicts
    let mut status_opts = StatusOptions::new();
    status_opts.include_untracked(false);
    let statuses = repo
        .statuses(Some(&mut status_opts))
        .map_err(|e| format!("Failed to get status: {}", e))?;

    let mut conflict_files = Vec::new();
    let mut has_conflicts = false;

    for entry in statuses.iter() {
        if entry.status().is_conflicted() {
            has_conflicts = true;
            if let Some(path) = entry.path() {
                conflict_files.push(path.to_string());
            }
        }
    }

    // Try to get rebase progress from git directory
    let git_dir = repo.path();
    let rebase_merge_dir = git_dir.join("rebase-merge");
    let rebase_apply_dir = git_dir.join("rebase-apply");

    let (remaining, total, current_commit) = if rebase_merge_dir.exists() {
        // Interactive rebase
        let msgnum = std::fs::read_to_string(rebase_merge_dir.join("msgnum"))
            .ok()
            .and_then(|s| s.trim().parse::<u32>().ok())
            .unwrap_or(0);
        let end = std::fs::read_to_string(rebase_merge_dir.join("end"))
            .ok()
            .and_then(|s| s.trim().parse::<u32>().ok())
            .unwrap_or(0);
        let stopped_sha = std::fs::read_to_string(rebase_merge_dir.join("stopped-sha"))
            .ok()
            .map(|s| s.trim().to_string());

        (end.saturating_sub(msgnum), end, stopped_sha)
    } else if rebase_apply_dir.exists() {
        // Regular rebase
        let next = std::fs::read_to_string(rebase_apply_dir.join("next"))
            .ok()
            .and_then(|s| s.trim().parse::<u32>().ok())
            .unwrap_or(0);
        let last = std::fs::read_to_string(rebase_apply_dir.join("last"))
            .ok()
            .and_then(|s| s.trim().parse::<u32>().ok())
            .unwrap_or(0);

        (last.saturating_sub(next) + 1, last, None)
    } else {
        (0, 0, None)
    };

    // Get paused commit info if we have a stopped sha
    let paused_commit = if let Some(ref sha) = current_commit {
        Oid::from_str(sha)
            .ok()
            .and_then(|oid| repo.find_commit(oid).ok())
            .map(|commit| {
                let hash = commit.id().to_string();
                let short_hash = hash[..7.min(hash.len())].to_string();
                let date = chrono::DateTime::from_timestamp(commit.time().seconds(), 0)
                    .map(|dt| dt.to_rfc3339())
                    .unwrap_or_default();

                RebaseCommit {
                    hash,
                    short_hash,
                    message: commit.message().unwrap_or("").to_string(),
                    author: commit.author().name().unwrap_or("").to_string(),
                    date,
                }
            })
    } else {
        None
    };

    Ok(RebaseStatus {
        in_progress,
        current_commit,
        remaining,
        total,
        has_conflicts,
        conflict_files,
        paused_commit,
    })
}

/// Start an interactive rebase with the given actions
/// Uses git CLI as git2 doesn't fully support interactive rebase
#[tauri::command]
pub async fn git_rebase_start(
    path: String,
    onto: String,
    commits: Vec<RebaseAction>,
) -> Result<RebaseStatus, String> {
    tokio::task::spawn_blocking(move || {
        // Validate that all actions are valid
        for action in &commits {
            match action.action.as_str() {
                "pick" | "reword" | "edit" | "squash" | "fixup" | "drop" => {}
                other => return Err(format!("Invalid rebase action: {}", other)),
            }
        }

        // Create a temporary todo file for the rebase
        let repo = find_repo(&path)?;
        let git_dir = repo.path();

        // Build the todo list content
        let mut todo_content = String::new();
        for action in &commits {
            // Get short hash from the commit
            let short_hash = if action.hash.len() > 7 {
                &action.hash[..7]
            } else {
                &action.hash
            };

            // Get commit message for the todo file
            let commit_message = Oid::from_str(&action.hash)
                .ok()
                .and_then(|oid| repo.find_commit(oid).ok())
                .and_then(|c| {
                    c.message()
                        .map(|m| m.lines().next().unwrap_or("").to_string())
                })
                .unwrap_or_default();

            todo_content.push_str(&format!(
                "{} {} {}\n",
                action.action, short_hash, commit_message
            ));
        }

        // Write the todo file to a temp location
        let todo_path = git_dir.join("rebase-todo-temp");
        std::fs::write(&todo_path, &todo_content)
            .map_err(|e| format!("Failed to write rebase todo file: {}", e))?;

        // Use git CLI for interactive rebase with our custom todo
        // Set GIT_SEQUENCE_EDITOR to cat our todo file
        let todo_path_str = todo_path.to_string_lossy().to_string();

        #[cfg(target_os = "windows")]
        let editor_cmd = format!("cmd /c type \"{}\" &&", todo_path_str);
        #[cfg(not(target_os = "windows"))]
        let editor_cmd = format!("cat \"{}\" #", todo_path_str);

        let output = git_command_with_timeout_env(
            &["rebase", "-i", &onto],
            Path::new(&path),
            &[("GIT_SEQUENCE_EDITOR", &editor_cmd)],
        )?;

        // Clean up temp file
        let _ = std::fs::remove_file(&todo_path);

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            // Check if it's a conflict (which is expected in some cases)
            if !stderr.contains("CONFLICT") && !stderr.contains("Stopped") {
                error!("Git rebase failed: {}", stderr);
                return Err(format!("Rebase failed: {}", stderr));
            }
        }

        info!("Started interactive rebase onto {}", onto);

        // Return current status
        git_rebase_status_sync(&path)
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Continue an in-progress rebase after resolving conflicts
#[tauri::command]
pub async fn git_rebase_continue(path: String) -> Result<RebaseStatus, String> {
    tokio::task::spawn_blocking(move || {
        // Use git CLI for continue with timeout
        let output = git_command_with_timeout_env(
            &["rebase", "--continue"],
            Path::new(&path),
            &[("GIT_EDITOR", "true")], // Auto-accept default messages
        )?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            // Check if it's a new conflict
            if stderr.contains("CONFLICT") {
                info!("Rebase continue hit a conflict");
            } else if stderr.contains("No changes") {
                // No changes, need to skip
                info!("No changes to commit, may need to skip");
            } else {
                error!("Git rebase --continue failed: {}", stderr);
                return Err(format!("Rebase continue failed: {}", stderr));
            }
        } else {
            info!("Rebase continued successfully");
        }

        // Return current status
        git_rebase_status_sync(&path)
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Skip the current commit during a rebase
#[tauri::command]
pub async fn git_rebase_skip(path: String) -> Result<RebaseStatus, String> {
    tokio::task::spawn_blocking(move || {
        let output = git_command_with_timeout(&["rebase", "--skip"], Path::new(&path))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            if stderr.contains("CONFLICT") {
                info!("Rebase skip hit another conflict");
            } else if !stderr.is_empty() {
                error!("Git rebase --skip failed: {}", stderr);
                return Err(format!("Rebase skip failed: {}", stderr));
            }
        } else {
            info!("Skipped current commit in rebase");
        }

        // Return current status
        git_rebase_status_sync(&path)
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Abort an in-progress rebase
#[tauri::command]
pub async fn git_rebase_abort(path: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        info!("Aborting rebase");
        let output = git_command_with_timeout(&["rebase", "--abort"], Path::new(&path))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Failed to abort rebase: {}", stderr));
        }

        info!("Rebase aborted successfully");
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

// ============================================================================
// Git Submodule Commands
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmoduleInfo {
    pub name: String,
    pub path: String,
    pub url: String,
    pub branch: Option<String>,
    pub head_id: Option<String>,
    pub status: String, // "uninitialized", "initialized", "modified"
}

/// List all submodules in the repository
#[tauri::command]
pub async fn git_submodule_list(path: String) -> Result<Vec<SubmoduleInfo>, String> {
    tokio::task::spawn_blocking(move || {
        let repo = find_repo(&path)?;

        let submodules = repo.submodules().map_err(|e| e.to_string())?;

        Ok(submodules
            .iter()
            .map(|sm| {
                let status = if sm.open().is_err() {
                    "uninitialized"
                } else if sm.head_id().is_none() {
                    "initialized"
                } else {
                    "modified"
                };

                SubmoduleInfo {
                    name: sm.name().unwrap_or("").to_string(),
                    path: sm.path().to_string_lossy().to_string(),
                    url: sm.url().unwrap_or("").to_string(),
                    branch: sm.branch().map(|s| s.to_string()),
                    head_id: sm.head_id().map(|id| id.to_string()),
                    status: status.to_string(),
                }
            })
            .collect())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Initialize a submodule
#[tauri::command]
pub async fn git_submodule_init(
    path: String,
    submodule_path: Option<String>,
) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);

        let output = if let Some(sp) = submodule_path {
            git_command_with_timeout(&["submodule", "init", &sp], repo_root_path)?
        } else {
            git_command_with_timeout(&["submodule", "init"], repo_root_path)?
        };

        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).to_string());
        }

        info!("Initialized submodule");
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Update submodules
#[tauri::command]
pub async fn git_submodule_update(path: String, init: bool, recursive: bool) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);

        let mut args = vec!["submodule", "update"];
        if init {
            args.push("--init");
        }
        if recursive {
            args.push("--recursive");
        }

        let output = git_command_with_timeout(&args, repo_root_path)?;

        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).to_string());
        }

        info!(
            "Updated submodules (init: {}, recursive: {})",
            init, recursive
        );
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Add a new submodule
#[tauri::command]
pub async fn git_submodule_add(
    path: String,
    url: String,
    submodule_path: Option<String>,
) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);

        let output = if let Some(ref sp) = submodule_path {
            git_command_with_timeout(&["submodule", "add", &url, sp], repo_root_path)?
        } else {
            git_command_with_timeout(&["submodule", "add", &url], repo_root_path)?
        };

        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).to_string());
        }

        info!("Added submodule: {} at {:?}", url, submodule_path);
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Sync submodule URLs
#[tauri::command]
pub async fn git_submodule_sync(path: String, recursive: bool) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);

        let mut args = vec!["submodule", "sync"];
        if recursive {
            args.push("--recursive");
        }

        let output = git_command_with_timeout(&args, repo_root_path)?;

        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).to_string());
        }

        info!("Synced submodule URLs (recursive: {})", recursive);
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Deinitialize a submodule
#[tauri::command]
pub async fn git_submodule_deinit(
    path: String,
    submodule_path: String,
    force: bool,
) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);

        let mut args = vec!["submodule", "deinit"];
        if force {
            args.push("--force");
        }
        args.push(&submodule_path);

        let output = git_command_with_timeout(&args, repo_root_path)?;

        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).to_string());
        }

        info!("Deinitialized submodule: {}", submodule_path);
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

// ============================================================================
// Git Tags Commands
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitTag {
    pub name: String,
    pub message: Option<String>,
    pub tagger: Option<String>,
    pub date: Option<String>,
    pub commit_sha: String,
    pub is_annotated: bool,
}

/// List all tags in the repository
#[tauri::command]
pub async fn git_list_tags(path: String) -> Result<Vec<GitTag>, String> {
    tokio::task::spawn_blocking(move || git_list_tags_sync(&path))
        .await
        .map_err(|e| format!("Task join error: {}", e))?
}

fn git_list_tags_sync(path: &str) -> Result<Vec<GitTag>, String> {
    let repo = find_repo(path)?;
    let mut tags = Vec::new();

    let tag_names = repo
        .tag_names(None)
        .map_err(|e| format!("Failed to get tags: {}", e))?;

    for tag_name in tag_names.iter().flatten() {
        let ref_name = format!("refs/tags/{}", tag_name);

        if let Ok(reference) = repo.find_reference(&ref_name) {
            let target_oid = reference
                .target()
                .ok_or_else(|| format!("Tag {} has no target", tag_name))?;

            // Try to peel to tag object (for annotated tags)
            let tag_info = if let Ok(tag_obj) = repo.find_tag(target_oid) {
                // Annotated tag
                let tagger = tag_obj.tagger();
                let date = tagger.as_ref().map(|t| {
                    chrono::DateTime::from_timestamp(t.when().seconds(), 0)
                        .map(|dt| dt.format("%Y-%m-%dT%H:%M:%SZ").to_string())
                        .unwrap_or_default()
                });

                let commit_sha = tag_obj
                    .target()
                    .map(|t| t.id().to_string())
                    .unwrap_or_else(|_| target_oid.to_string());

                GitTag {
                    name: tag_name.to_string(),
                    message: tag_obj.message().map(|s| s.to_string()),
                    tagger: tagger.and_then(|t| t.name().map(|s| s.to_string())),
                    date,
                    commit_sha,
                    is_annotated: true,
                }
            } else {
                // Lightweight tag - points directly to a commit
                let commit_sha = reference
                    .peel_to_commit()
                    .map(|c| c.id().to_string())
                    .unwrap_or_else(|_| target_oid.to_string());

                GitTag {
                    name: tag_name.to_string(),
                    message: None,
                    tagger: None,
                    date: None,
                    commit_sha,
                    is_annotated: false,
                }
            };

            tags.push(tag_info);
        }
    }

    // Sort tags by name (descending, so newer versions appear first)
    tags.sort_by(|a, b| b.name.cmp(&a.name));

    Ok(tags)
}

/// Create a new tag (lightweight or annotated)
#[tauri::command]
pub async fn git_create_tag(
    path: String,
    name: String,
    message: Option<String>,
    target: Option<String>,
) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo = find_repo(&path)?;

        // Get the target commit (default to HEAD)
        let target_oid = if let Some(ref target_ref) = target {
            repo.revparse_single(target_ref)
                .map_err(|e| format!("Failed to find target '{}': {}", target_ref, e))?
                .id()
        } else {
            repo.head()
                .map_err(|e| format!("Failed to get HEAD: {}", e))?
                .target()
                .ok_or_else(|| "HEAD has no target".to_string())?
        };

        let target_commit = repo
            .find_object(target_oid, None)
            .map_err(|e| format!("Failed to find target object: {}", e))?;

        if let Some(msg) = message {
            // Create annotated tag
            let signature = repo
                .signature()
                .map_err(|e| format!("Failed to get signature: {}", e))?;

            repo.tag(&name, &target_commit, &signature, &msg, false)
                .map_err(|e| format!("Failed to create annotated tag: {}", e))?;

            info!("Created annotated tag: {} -> {}", name, target_oid);
        } else {
            // Create lightweight tag
            repo.tag_lightweight(&name, &target_commit, false)
                .map_err(|e| format!("Failed to create lightweight tag: {}", e))?;

            info!("Created lightweight tag: {} -> {}", name, target_oid);
        }

        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Delete a tag
#[tauri::command]
pub async fn git_delete_tag(path: String, name: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo = find_repo(&path)?;

        // Find and delete the tag reference
        let ref_name = format!("refs/tags/{}", name);
        let mut reference = repo
            .find_reference(&ref_name)
            .map_err(|e| format!("Tag '{}' not found: {}", name, e))?;

        reference
            .delete()
            .map_err(|e| format!("Failed to delete tag '{}': {}", name, e))?;

        info!("Deleted tag: {}", name);
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Push a tag to remote
#[tauri::command]
pub async fn git_push_tag(
    path: String,
    name: String,
    remote: Option<String>,
) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);
        let remote_name = remote.unwrap_or_else(|| "origin".to_string());
        let tag_ref = format!("refs/tags/{}", name);

        let output = git_command_with_timeout(&["push", &remote_name, &tag_ref], repo_root_path)?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Failed to push tag '{}': {}", name, stderr));
        }

        info!("Pushed tag '{}' to remote '{}'", name, remote_name);
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Delete a tag from remote
#[tauri::command]
pub async fn git_delete_remote_tag(
    path: String,
    name: String,
    remote: Option<String>,
) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);
        let remote_name = remote.unwrap_or_else(|| "origin".to_string());
        let tag_ref = format!("refs/tags/{}", name);

        let output = git_command_with_timeout(
            &["push", &remote_name, "--delete", &tag_ref],
            repo_root_path,
        )?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!(
                "Failed to delete remote tag '{}': {}",
                name, stderr
            ));
        }

        info!("Deleted tag '{}' from remote '{}'", name, remote_name);
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Checkout a tag (creates detached HEAD)
#[tauri::command]
pub async fn git_checkout_tag(path: String, name: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);
        let tag_ref = format!("tags/{}", name);

        let output = git_command_with_timeout(&["checkout", &tag_ref], repo_root_path)?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Failed to checkout tag '{}': {}", name, stderr));
        }

        info!("Checked out tag: {}", name);
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

// ============================================================================
// Git Remote Management Commands
// ============================================================================

/// Add a new remote to the repository
#[tauri::command]
pub async fn git_add_remote(path: String, name: String, url: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo = find_repo(&path)?;

        repo.remote(&name, &url)
            .map_err(|e| format!("Failed to add remote '{}': {}", name, e))?;

        info!("Added remote '{}' with URL: {}", name, url);
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Remove a remote from the repository
#[tauri::command]
pub async fn git_remove_remote(path: String, name: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo = find_repo(&path)?;

        repo.remote_delete(&name)
            .map_err(|e| format!("Failed to remove remote '{}': {}", name, e))?;

        info!("Removed remote '{}'", name);
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Set the URL of an existing remote
#[tauri::command]
pub async fn git_set_remote_url(path: String, name: String, url: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo = find_repo(&path)?;

        repo.remote_set_url(&name, &url)
            .map_err(|e| format!("Failed to set URL for remote '{}': {}", name, e))?;

        info!("Updated remote '{}' URL to: {}", name, url);
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Set the push URL of an existing remote (separate from fetch URL)
#[tauri::command]
pub async fn git_set_remote_push_url(
    path: String,
    name: String,
    url: String,
) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo = find_repo(&path)?;

        repo.remote_set_pushurl(&name, Some(&url))
            .map_err(|e| format!("Failed to set push URL for remote '{}': {}", name, e))?;

        info!("Updated remote '{}' push URL to: {}", name, url);
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Rename a remote
#[tauri::command]
pub async fn git_rename_remote(
    path: String,
    old_name: String,
    new_name: String,
) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo = find_repo(&path)?;

        repo.remote_rename(&old_name, &new_name).map_err(|e| {
            format!(
                "Failed to rename remote '{}' to '{}': {:?}",
                old_name, new_name, e
            )
        })?;

        info!("Renamed remote '{}' to '{}'", old_name, new_name);
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

// ============================================================================
// Git Fetch and Push with Options Commands
// ============================================================================

/// Fetch from a remote with configurable options
/// - prune: Remove remote-tracking references that no longer exist on the remote
/// - tags: Fetch all tags from the remote
#[tauri::command]
pub async fn git_fetch_with_options(
    path: String,
    remote: Option<String>,
    prune: bool,
    tags: bool,
) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);
        let remote_name = remote.unwrap_or_else(|| "origin".to_string());

        let mut args = vec!["fetch", remote_name.as_str()];

        if prune {
            args.push("--prune");
        }

        if tags {
            args.push("--tags");
        }

        info!(
            "Fetching from '{}' with prune={}, tags={}",
            remote_name, prune, tags
        );

        let output = git_command_with_timeout(&args, repo_root_path)?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!(
                "Failed to fetch from '{}': {}",
                remote_name, stderr
            ));
        }

        info!("Fetch completed successfully from '{}'", remote_name);
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Push to a remote with --follow-tags option
/// This pushes annotated tags that are reachable from the pushed commits
#[tauri::command]
pub async fn git_push_with_tags(
    path: String,
    remote: Option<String>,
    branch: Option<String>,
    follow_tags: bool,
) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);
        let remote_name = remote.unwrap_or_else(|| "origin".to_string());

        let mut args = vec!["push", remote_name.as_str()];

        // Add branch if specified
        let branch_ref;
        if let Some(ref b) = branch {
            branch_ref = b.clone();
            args.push(&branch_ref);
        }

        if follow_tags {
            args.push("--follow-tags");
        }

        info!(
            "Pushing to '{}' with follow_tags={}",
            remote_name, follow_tags
        );

        let output = git_command_with_timeout(&args, repo_root_path)?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Failed to push to '{}': {}", remote_name, stderr));
        }

        info!("Push completed successfully to '{}'", remote_name);
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Pull from a remote (convenience command)
#[tauri::command]
pub async fn git_pull(
    path: String,
    remote: Option<String>,
    branch: Option<String>,
) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);
        let remote_name = remote.unwrap_or_else(|| "origin".to_string());

        let mut args = vec!["pull", remote_name.as_str()];

        let branch_ref;
        if let Some(ref b) = branch {
            branch_ref = b.clone();
            args.push(&branch_ref);
        }

        info!("Pulling from '{}'", remote_name);

        let output = git_command_with_timeout(&args, repo_root_path)?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Failed to pull from '{}': {}", remote_name, stderr));
        }

        info!("Pull completed successfully from '{}'", remote_name);
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Pull with rebase from a remote
#[tauri::command]
pub async fn git_pull_rebase(
    path: String,
    remote: Option<String>,
    branch: Option<String>,
) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);
        let remote_name = remote.unwrap_or_else(|| "origin".to_string());

        let mut args = vec!["pull", "--rebase", remote_name.as_str()];

        let branch_ref;
        if let Some(ref b) = branch {
            branch_ref = b.clone();
            args.push(&branch_ref);
        }

        info!("Pulling with rebase from '{}'", remote_name);

        let output = git_command_with_timeout(&args, repo_root_path)?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!(
                "Failed to pull with rebase from '{}': {}",
                remote_name, stderr
            ));
        }

        info!(
            "Pull with rebase completed successfully from '{}'",
            remote_name
        );
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Basic fetch from a remote (convenience command)
#[tauri::command]
pub async fn git_fetch(path: String, remote: Option<String>) -> Result<(), String> {
    git_fetch_with_options(path, remote, false, false).await
}

/// Basic push to a remote (convenience command)
#[tauri::command]
pub async fn git_push(
    path: String,
    remote: Option<String>,
    branch: Option<String>,
) -> Result<(), String> {
    git_push_with_tags(path, remote, branch, false).await
}

// ============================================================================
// Git Worktree Commands
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorktreeInfo {
    pub path: String,
    pub head: Option<String>,
    pub branch: Option<String>,
    pub is_bare: bool,
    pub is_detached: bool,
    pub is_locked: bool,
    pub lock_reason: Option<String>,
    pub prunable: bool,
}

/// List all worktrees in the repository (sync version for internal use)
fn git_worktree_list_sync(path: &str) -> Result<Vec<WorktreeInfo>, String> {
    let repo_root = get_repo_root(path)?;
    let repo_root_path = Path::new(&repo_root);

    // Use git worktree list --porcelain for machine-readable output
    let output = git_command_with_timeout(&["worktree", "list", "--porcelain"], repo_root_path)?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Failed to list worktrees: {}", stderr));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut worktrees = Vec::new();
    let mut current_worktree: Option<WorktreeInfo> = None;

    for line in stdout.lines() {
        if line.starts_with("worktree ") {
            // Save previous worktree if any
            if let Some(wt) = current_worktree.take() {
                worktrees.push(wt);
            }
            // Start new worktree
            let worktree_path = line.strip_prefix("worktree ").unwrap_or("").to_string();
            current_worktree = Some(WorktreeInfo {
                path: worktree_path,
                head: None,
                branch: None,
                is_bare: false,
                is_detached: false,
                is_locked: false,
                lock_reason: None,
                prunable: false,
            });
        } else if let Some(ref mut wt) = current_worktree {
            if line.starts_with("HEAD ") {
                wt.head = Some(line.strip_prefix("HEAD ").unwrap_or("").to_string());
            } else if line.starts_with("branch ") {
                let branch = line
                    .strip_prefix("branch refs/heads/")
                    .unwrap_or(line.strip_prefix("branch ").unwrap_or(""));
                wt.branch = Some(branch.to_string());
            } else if line == "bare" {
                wt.is_bare = true;
            } else if line == "detached" {
                wt.is_detached = true;
            } else if line == "locked" {
                wt.is_locked = true;
            } else if line.starts_with("locked ") {
                wt.is_locked = true;
                wt.lock_reason = Some(line.strip_prefix("locked ").unwrap_or("").to_string());
            } else if line == "prunable" {
                wt.prunable = true;
            }
        }
    }

    // Don't forget the last worktree
    if let Some(wt) = current_worktree {
        worktrees.push(wt);
    }

    Ok(worktrees)
}

/// List all worktrees in the repository
#[tauri::command]
pub async fn git_worktree_list(path: String) -> Result<Vec<WorktreeInfo>, String> {
    tokio::task::spawn_blocking(move || git_worktree_list_sync(&path))
        .await
        .map_err(|e| format!("Task join error: {}", e))?
}

/// Add a new worktree
#[tauri::command]
pub async fn git_worktree_add(
    path: String,
    worktree_path: String,
    branch: Option<String>,
    new_branch: Option<String>,
    commit: Option<String>,
    force: bool,
    detach: bool,
) -> Result<WorktreeInfo, String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);

        let mut args = vec!["worktree", "add"];

        if force {
            args.push("--force");
        }

        if detach {
            args.push("--detach");
        }

        // Handle new branch creation
        let new_branch_owned;
        if let Some(ref nb) = new_branch {
            args.push("-b");
            new_branch_owned = nb.clone();
            args.push(&new_branch_owned);
        }

        args.push(&worktree_path);

        // Add branch or commit to checkout
        let branch_owned;
        let commit_owned;
        if let Some(ref b) = branch {
            branch_owned = b.clone();
            args.push(&branch_owned);
        } else if let Some(ref c) = commit {
            commit_owned = c.clone();
            args.push(&commit_owned);
        }

        info!("Adding worktree at: {}", worktree_path);

        let output = git_command_with_timeout(&args, repo_root_path)?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Failed to add worktree: {}", stderr));
        }

        // Return info about the newly created worktree
        let worktrees = git_worktree_list_sync(&path)?;
        worktrees
            .into_iter()
            .find(|wt| wt.path.ends_with(&worktree_path) || wt.path == worktree_path)
            .ok_or_else(|| "Failed to find created worktree".to_string())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Remove a worktree
#[tauri::command]
pub async fn git_worktree_remove(
    path: String,
    worktree_path: String,
    force: bool,
) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);

        let mut args = vec!["worktree", "remove"];

        if force {
            args.push("--force");
        }

        args.push(&worktree_path);

        info!("Removing worktree: {}", worktree_path);

        let output = git_command_with_timeout(&args, repo_root_path)?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Failed to remove worktree: {}", stderr));
        }

        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Lock a worktree to prevent it from being pruned
#[tauri::command]
pub async fn git_worktree_lock(
    path: String,
    worktree_path: String,
    reason: Option<String>,
) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);

        let mut args = vec!["worktree", "lock"];

        let reason_owned;
        if let Some(ref r) = reason {
            args.push("--reason");
            reason_owned = r.clone();
            args.push(&reason_owned);
        }

        args.push(&worktree_path);

        info!("Locking worktree: {}", worktree_path);

        let output = git_command_with_timeout(&args, repo_root_path)?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Failed to lock worktree: {}", stderr));
        }

        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Unlock a locked worktree
#[tauri::command]
pub async fn git_worktree_unlock(path: String, worktree_path: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);

        let args = vec!["worktree", "unlock", &worktree_path];

        info!("Unlocking worktree: {}", worktree_path);

        let output = git_command_with_timeout(&args, repo_root_path)?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Failed to unlock worktree: {}", stderr));
        }

        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Move a worktree to a new location
#[tauri::command]
pub async fn git_worktree_move(
    path: String,
    worktree_path: String,
    new_path: String,
) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);

        let args = vec!["worktree", "move", &worktree_path, &new_path];

        info!("Moving worktree from {} to {}", worktree_path, new_path);

        let output = git_command_with_timeout(&args, repo_root_path)?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Failed to move worktree: {}", stderr));
        }

        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Repair worktree administrative files
#[tauri::command]
pub async fn git_worktree_repair(
    path: String,
    worktree_paths: Option<Vec<String>>,
) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);

        let mut args = vec!["worktree", "repair"];

        let paths_owned: Vec<String>;
        if let Some(ref paths) = worktree_paths {
            paths_owned = paths.clone();
            for p in &paths_owned {
                args.push(p.as_str());
            }
        }

        info!("Repairing worktrees");

        let output = git_command_with_timeout(&args, repo_root_path)?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Failed to repair worktrees: {}", stderr));
        }

        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Prune worktree information (removes stale entries)
#[tauri::command]
pub async fn git_worktree_prune(path: String, dry_run: bool) -> Result<Vec<String>, String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);

        let mut args = vec!["worktree", "prune"];

        if dry_run {
            args.push("--dry-run");
            args.push("-v"); // Verbose to see what would be pruned
        }

        info!("Pruning worktrees (dry_run: {})", dry_run);

        let output = git_command_with_timeout(&args, repo_root_path)?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Failed to prune worktrees: {}", stderr));
        }

        // Parse output to return list of pruned/would-be-pruned paths
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr_str = String::from_utf8_lossy(&output.stderr);
        let combined = format!("{}\n{}", stdout, stderr_str);

        let pruned: Vec<String> = combined
            .lines()
            .filter(|line| line.contains("Removing") || line.contains("would prune"))
            .map(|line| line.to_string())
            .collect();

        Ok(pruned)
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

// ============================================================================
// Git LFS Commands
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LFSStatus {
    pub installed: bool,
    pub initialized: bool,
    pub version: Option<String>,
    pub tracked_patterns: Vec<String>,
    pub files_count: u32,
    pub files_size: u64,
    pub lfs_files: Vec<LFSFileEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LFSFileEntry {
    pub path: String,
    pub size: u64,
    pub oid: Option<String>,
    pub downloaded: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LFSFileInfo {
    pub path: String,
    pub is_lfs: bool,
    pub size: u64,
    pub oid: Option<String>,
    pub downloaded: bool,
    pub pointer_size: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LFSDirSummary {
    pub total_files: u32,
    pub lfs_files: u32,
    pub total_size: u64,
    pub lfs_size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LFSLock {
    pub id: String,
    pub path: String,
    pub owner: String,
    pub locked_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LFSTrackPreviewFile {
    pub path: String,
    pub size: u64,
    pub would_track: bool,
}

/// Check Git LFS status for a repository
#[tauri::command]
pub async fn git_lfs_status(path: String) -> Result<LFSStatus, String> {
    tokio::task::spawn_blocking(move || git_lfs_status_sync(&path))
        .await
        .map_err(|e| format!("Task join error: {}", e))?
}

fn git_lfs_status_sync(path: &str) -> Result<LFSStatus, String> {
    let repo_root = get_repo_root(path)?;
    let repo_root_path = Path::new(&repo_root);

    // Check if git-lfs is installed
    let version_output = git_command_with_timeout(&["lfs", "version"], repo_root_path);
    let (installed, version) = match version_output {
        Ok(output) if output.status.success() => {
            let version_str = String::from_utf8_lossy(&output.stdout);
            let version = version_str.lines().next().map(|s| s.trim().to_string());
            (true, version)
        }
        _ => (false, None),
    };

    if !installed {
        return Ok(LFSStatus {
            installed: false,
            initialized: false,
            version: None,
            tracked_patterns: Vec::new(),
            files_count: 0,
            files_size: 0,
            lfs_files: Vec::new(),
        });
    }

    // Check if LFS is initialized in this repo (look for .gitattributes with LFS patterns)
    let gitattributes_path = Path::new(&repo_root).join(".gitattributes");
    let initialized = gitattributes_path.exists() && {
        std::fs::read_to_string(&gitattributes_path)
            .map(|content| content.contains("filter=lfs"))
            .unwrap_or(false)
    };

    // Get tracked patterns
    let track_output = git_command_with_timeout(&["lfs", "track"], repo_root_path);
    let tracked_patterns = match track_output {
        Ok(output) if output.status.success() => {
            let stdout = String::from_utf8_lossy(&output.stdout);
            stdout
                .lines()
                .filter(|line| line.contains(" ("))
                .map(|line| {
                    // Format: "    *.psd (.gitattributes)"
                    line.trim().split(" (").next().unwrap_or("").to_string()
                })
                .filter(|s| !s.is_empty())
                .collect()
        }
        _ => Vec::new(),
    };

    // Get LFS files status
    let ls_files_output = git_command_with_timeout(&["lfs", "ls-files", "-l"], repo_root_path);
    let mut lfs_files = Vec::new();
    let mut files_size: u64 = 0;

    if let Ok(output) = ls_files_output {
        if output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            for line in stdout.lines() {
                // Format: "oid - path" or "oid * path" (* means downloaded)
                let parts: Vec<&str> = line.splitn(3, |c| c == '-' || c == '*').collect();
                if parts.len() >= 2 {
                    let oid = parts[0].trim();
                    let downloaded = line.contains(" * ");
                    let file_path = parts.last().unwrap_or(&"").trim();

                    // Try to get file size
                    let size = std::fs::metadata(Path::new(&repo_root).join(file_path))
                        .map(|m| m.len())
                        .unwrap_or(0);

                    files_size += size;

                    lfs_files.push(LFSFileEntry {
                        path: file_path.to_string(),
                        size,
                        oid: Some(oid.to_string()),
                        downloaded,
                    });
                }
            }
        }
    }

    Ok(LFSStatus {
        installed,
        initialized,
        version,
        tracked_patterns,
        files_count: lfs_files.len() as u32,
        files_size,
        lfs_files,
    })
}

/// Initialize Git LFS in a repository
#[tauri::command]
pub async fn git_lfs_init(path: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);

        let output = git_command_with_timeout(&["lfs", "install", "--local"], repo_root_path)?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Failed to initialize Git LFS: {}", stderr));
        }

        info!("Git LFS initialized in: {}", repo_root);
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Track files matching a pattern with Git LFS
#[tauri::command]
pub async fn git_lfs_track(path: String, pattern: String, migrate: bool) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);

        // First, add the track pattern
        let output = git_command_with_timeout(&["lfs", "track", &pattern], repo_root_path)?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Failed to track pattern '{}': {}", pattern, stderr));
        }

        // If migrate is requested, migrate existing files
        if migrate {
            let migrate_output = git_command_with_timeout(
                &["lfs", "migrate", "import", "--include", &pattern, "--yes"],
                repo_root_path,
            )?;

            if !migrate_output.status.success() {
                let stderr = String::from_utf8_lossy(&migrate_output.stderr);
                warn!("LFS migration warning: {}", stderr);
                // Don't fail completely, tracking was successful
            }
        }

        info!("Git LFS tracking pattern added: {}", pattern);
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Stop tracking files matching a pattern
#[tauri::command]
pub async fn git_lfs_untrack(path: String, pattern: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);

        let output = git_command_with_timeout(&["lfs", "untrack", &pattern], repo_root_path)?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!(
                "Failed to untrack pattern '{}': {}",
                pattern, stderr
            ));
        }

        info!("Git LFS untracked pattern: {}", pattern);
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Preview which files would be tracked by a pattern
#[tauri::command]
pub async fn git_lfs_track_preview(
    path: String,
    pattern: String,
) -> Result<Vec<LFSTrackPreviewFile>, String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;

        // Use glob to find matching files
        let _glob_pattern = format!("{}/{}", repo_root, pattern);
        let mut files = Vec::new();

        // Try to match the pattern using walkdir and glob-like matching
        let pattern_matcher =
            glob::Pattern::new(&pattern).map_err(|e| format!("Invalid pattern: {}", e))?;

        for entry in walkdir::WalkDir::new(&repo_root)
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().is_file())
        {
            let relative_path = entry
                .path()
                .strip_prefix(&repo_root)
                .unwrap_or(entry.path())
                .to_string_lossy()
                .to_string()
                .replace('\\', "/");

            if pattern_matcher.matches(&relative_path)
                || relative_path.ends_with(pattern.trim_start_matches("*"))
            {
                let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                files.push(LFSTrackPreviewFile {
                    path: relative_path,
                    size,
                    would_track: true,
                });
            }
        }

        Ok(files)
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Fetch LFS files from remote
#[tauri::command]
pub async fn git_lfs_fetch(
    path: String,
    include: Option<String>,
    exclude: Option<String>,
) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);

        let mut args = vec!["lfs", "fetch"];

        let include_owned;
        if let Some(ref inc) = include {
            args.push("--include");
            include_owned = inc.clone();
            args.push(&include_owned);
        }

        let exclude_owned;
        if let Some(ref exc) = exclude {
            args.push("--exclude");
            exclude_owned = exc.clone();
            args.push(&exclude_owned);
        }

        info!("Fetching LFS files");

        let output = git_command_with_timeout(&args, repo_root_path)?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Failed to fetch LFS files: {}", stderr));
        }

        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Pull LFS files (fetch + checkout)
#[tauri::command]
pub async fn git_lfs_pull(
    path: String,
    include: Option<String>,
    exclude: Option<String>,
) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);

        let mut args = vec!["lfs", "pull"];

        let include_owned;
        if let Some(ref inc) = include {
            args.push("--include");
            include_owned = inc.clone();
            args.push(&include_owned);
        }

        let exclude_owned;
        if let Some(ref exc) = exclude {
            args.push("--exclude");
            exclude_owned = exc.clone();
            args.push(&exclude_owned);
        }

        info!("Pulling LFS files");

        let output = git_command_with_timeout(&args, repo_root_path)?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Failed to pull LFS files: {}", stderr));
        }

        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Push LFS files to remote
#[tauri::command]
pub async fn git_lfs_push(path: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);

        info!("Pushing LFS files");

        let output = git_command_with_timeout(&["lfs", "push", "--all", "origin"], repo_root_path)?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Failed to push LFS files: {}", stderr));
        }

        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Prune old LFS files from local cache
#[tauri::command]
pub async fn git_lfs_prune(path: String, dry_run: bool) -> Result<Vec<String>, String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);

        let mut args = vec!["lfs", "prune"];

        if dry_run {
            args.push("--dry-run");
        }

        info!("Pruning LFS cache (dry_run: {})", dry_run);

        let output = git_command_with_timeout(&args, repo_root_path)?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Failed to prune LFS cache: {}", stderr));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let pruned: Vec<String> = stdout.lines().map(|s| s.to_string()).collect();

        Ok(pruned)
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Lock an LFS file to prevent others from editing
#[tauri::command]
pub async fn git_lfs_lock(path: String, file_path: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);

        let output = git_command_with_timeout(&["lfs", "lock", &file_path], repo_root_path)?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Failed to lock file '{}': {}", file_path, stderr));
        }

        info!("Locked LFS file: {}", file_path);
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Unlock an LFS file
#[tauri::command]
pub async fn git_lfs_unlock(path: String, file_path: String, force: bool) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);

        let mut args = vec!["lfs", "unlock"];

        if force {
            args.push("--force");
        }

        args.push(&file_path);

        let output = git_command_with_timeout(&args, repo_root_path)?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Failed to unlock file '{}': {}", file_path, stderr));
        }

        info!("Unlocked LFS file: {}", file_path);
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// List all LFS file locks
#[tauri::command]
pub async fn git_lfs_locks(path: String) -> Result<Vec<LFSLock>, String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);

        let output = git_command_with_timeout(&["lfs", "locks", "--json"], repo_root_path)?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Failed to list LFS locks: {}", stderr));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);

        // Parse JSON output
        let locks: Vec<LFSLock> = serde_json::from_str(&stdout).unwrap_or_else(|_| {
            // Fallback: parse non-JSON output
            stdout
                .lines()
                .filter_map(|line| {
                    let parts: Vec<&str> = line.split('\t').collect();
                    if parts.len() >= 3 {
                        Some(LFSLock {
                            id: parts.get(0).unwrap_or(&"").to_string(),
                            path: parts.get(1).unwrap_or(&"").to_string(),
                            owner: parts.get(2).unwrap_or(&"").to_string(),
                            locked_at: parts.get(3).unwrap_or(&"").to_string(),
                        })
                    } else {
                        None
                    }
                })
                .collect()
        });

        Ok(locks)
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Get detailed info about an LFS file
#[tauri::command]
pub async fn git_lfs_file_info(path: String, file_path: String) -> Result<LFSFileInfo, String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);
        let full_path = Path::new(&repo_root).join(&file_path);

        // Check if file is tracked by LFS
        let output =
            git_command_with_timeout(&["lfs", "ls-files", "-l", &file_path], repo_root_path)?;

        let stdout = String::from_utf8_lossy(&output.stdout);
        let is_lfs = !stdout.trim().is_empty();

        let (oid, downloaded) = if is_lfs {
            let parts: Vec<&str> = stdout.split_whitespace().collect();
            let oid = parts.first().map(|s| s.to_string());
            let downloaded = stdout.contains(" * ");
            (oid, downloaded)
        } else {
            (None, false)
        };

        let size = std::fs::metadata(&full_path).map(|m| m.len()).unwrap_or(0);

        // Get pointer file size if it's an LFS file
        let pointer_size = if is_lfs && !downloaded {
            // Pointer files are typically ~130 bytes
            Some(size)
        } else {
            None
        };

        Ok(LFSFileInfo {
            path: file_path,
            is_lfs,
            size,
            oid,
            downloaded,
            pointer_size,
        })
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Get summary of LFS usage in a directory
#[tauri::command]
pub async fn git_lfs_dir_summary(
    path: String,
    dir_path: Option<String>,
) -> Result<LFSDirSummary, String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let target_dir = dir_path.unwrap_or_else(|| repo_root.clone());
        let target_path = Path::new(&target_dir);

        let mut total_files: u32 = 0;
        let mut lfs_files: u32 = 0;
        let mut total_size: u64 = 0;
        let mut lfs_size: u64 = 0;

        // Get LFS file list for comparison
        let lfs_output = git_command_with_timeout(&["lfs", "ls-files"], Path::new(&repo_root))?;
        let lfs_stdout = String::from_utf8_lossy(&lfs_output.stdout);
        let lfs_paths: std::collections::HashSet<String> = lfs_stdout
            .lines()
            .filter_map(|line| {
                let parts: Vec<&str> = line.splitn(3, |c| c == '-' || c == '*').collect();
                parts.last().map(|p| p.trim().to_string())
            })
            .collect();

        // Walk the directory
        for entry in walkdir::WalkDir::new(target_path)
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().is_file())
        {
            let relative_path = entry
                .path()
                .strip_prefix(&repo_root)
                .unwrap_or(entry.path())
                .to_string_lossy()
                .to_string()
                .replace('\\', "/");

            let size = entry.metadata().map(|m| m.len()).unwrap_or(0);

            total_files += 1;
            total_size += size;

            if lfs_paths.contains(&relative_path) {
                lfs_files += 1;
                lfs_size += size;
            }
        }

        Ok(LFSDirSummary {
            total_files,
            lfs_files,
            total_size,
            lfs_size,
        })
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

// ============================================================================
// Git Clone Commands
// ============================================================================

/// Progress information for git clone operation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloneProgress {
    pub stage: String, // "counting", "compressing", "receiving", "resolving", "checking_out"
    pub current: u32,
    pub total: u32,
    pub bytes_received: Option<u64>,
    pub message: Option<String>,
}

/// Clone a git repository with progress events
#[tauri::command]
pub async fn git_clone(
    url: String,
    target_dir: String,
    app: tauri::AppHandle,
) -> Result<String, String> {
    git_clone_internal(url, target_dir, false, app).await
}

/// Clone a git repository with submodules recursively
#[tauri::command]
pub async fn git_clone_recursive(
    url: String,
    target_dir: String,
    app: tauri::AppHandle,
) -> Result<String, String> {
    git_clone_internal(url, target_dir, true, app).await
}

/// Internal clone implementation with progress tracking
async fn git_clone_internal(
    url: String,
    target_dir: String,
    recursive: bool,
    app: tauri::AppHandle,
) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        use std::io::{BufRead, BufReader};
        use std::process::Stdio;

        let target_path = Path::new(&target_dir);

        // Create parent directory if it doesn't exist
        if let Some(parent) = target_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create parent directory: {}", e))?;
        }

        // Build clone command with progress
        let mut args = vec!["clone", "--progress"];
        if recursive {
            args.push("--recurse-submodules");
        }
        args.push(&url);
        args.push(&target_dir);

        info!(
            "Cloning repository from {} to {} (recursive: {})",
            url, target_dir, recursive
        );

        // Emit initial progress
        let _ = app.emit(
            "git:clone-progress",
            CloneProgress {
                stage: "starting".to_string(),
                current: 0,
                total: 0,
                bytes_received: None,
                message: Some(format!("Cloning {}", url)),
            },
        );

        // Spawn git clone process
        let mut child = process_utils::command("git")
            .args(&args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Failed to spawn git clone: {}", e))?;

        // Git outputs progress to stderr
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| "Failed to capture stderr".to_string())?;

        let reader = BufReader::new(stderr);
        let app_clone = app.clone();

        // Process stderr for progress in a separate thread
        let progress_handle = std::thread::spawn(move || {
            for line in reader.lines() {
                if let Ok(line) = line {
                    // Parse git progress output
                    let progress = parse_git_progress(&line);
                    let _ = app_clone.emit("git:clone-progress", progress);
                }
            }
        });

        // Wait for the process to complete with timeout (10 minutes for clone)
        let clone_timeout = Duration::from_secs(600);
        let start = Instant::now();

        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    // Wait for progress thread to finish
                    let _ = progress_handle.join();

                    if status.success() {
                        // Emit completion
                        let _ = app.emit(
                            "git:clone-progress",
                            CloneProgress {
                                stage: "complete".to_string(),
                                current: 100,
                                total: 100,
                                bytes_received: None,
                                message: Some("Clone completed successfully".to_string()),
                            },
                        );

                        info!("Clone completed successfully: {}", target_dir);
                        return Ok(target_dir);
                    } else {
                        // Emit error
                        let _ = app.emit(
                            "git:clone-progress",
                            CloneProgress {
                                stage: "error".to_string(),
                                current: 0,
                                total: 0,
                                bytes_received: None,
                                message: Some("Clone failed".to_string()),
                            },
                        );
                        return Err("Git clone failed".to_string());
                    }
                }
                Ok(None) => {
                    if start.elapsed() > clone_timeout {
                        let _ = child.kill();
                        return Err("Git clone timed out after 10 minutes".to_string());
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
                Err(e) => {
                    return Err(format!("Error waiting for git clone: {}", e));
                }
            }
        }
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Parse git progress output into CloneProgress struct
fn parse_git_progress(line: &str) -> CloneProgress {
    let line = line.trim();

    // Parse patterns like:
    // "Receiving objects:  75% (3/4), 1.50 KiB | 1.50 MiB/s"
    // "Resolving deltas: 100% (5/5), done."
    // "Checking out files: 100% (10/10)"

    let (stage, progress) =
        if line.contains("Counting objects") || line.contains("Enumerating objects") {
            ("counting", extract_progress(line))
        } else if line.contains("Compressing objects") {
            ("compressing", extract_progress(line))
        } else if line.contains("Receiving objects") {
            ("receiving", extract_progress(line))
        } else if line.contains("Resolving deltas") {
            ("resolving", extract_progress(line))
        } else if line.contains("Checking out files") {
            ("checking_out", extract_progress(line))
        } else if line.contains("Cloning into") {
            ("starting", (0, 0))
        } else if line.contains("Updating files") {
            ("updating", extract_progress(line))
        } else {
            ("unknown", (0, 0))
        };

    // Extract bytes if present (e.g., "1.50 KiB")
    let bytes_received = extract_bytes(line);

    CloneProgress {
        stage: stage.to_string(),
        current: progress.0,
        total: progress.1,
        bytes_received,
        message: Some(line.to_string()),
    }
}

/// Extract progress numbers from a line like "75% (3/4)"
fn extract_progress(line: &str) -> (u32, u32) {
    // Try to find pattern like "(3/4)" or "75%"
    if let Some(paren_start) = line.find('(') {
        if let Some(paren_end) = line.find(')') {
            let inner = &line[paren_start + 1..paren_end];
            if let Some(slash_pos) = inner.find('/') {
                let current = inner[..slash_pos].trim().parse::<u32>().unwrap_or(0);
                let total = inner[slash_pos + 1..].trim().parse::<u32>().unwrap_or(0);
                return (current, total);
            }
        }
    }

    // Try percentage
    if let Some(pct_pos) = line.find('%') {
        let before_pct = &line[..pct_pos];
        if let Some(last_space) = before_pct.rfind(|c: char| !c.is_ascii_digit()) {
            let pct_str = &before_pct[last_space + 1..];
            if let Ok(pct) = pct_str.parse::<u32>() {
                return (pct, 100);
            }
        }
    }

    (0, 0)
}

/// Extract bytes from progress line
fn extract_bytes(line: &str) -> Option<u64> {
    // Look for patterns like "1.50 KiB", "10 MiB", etc.
    let re_patterns = [
        (r"(\d+(?:\.\d+)?)\s*KiB", 1024u64),
        (r"(\d+(?:\.\d+)?)\s*MiB", 1024 * 1024),
        (r"(\d+(?:\.\d+)?)\s*GiB", 1024 * 1024 * 1024),
        (r"(\d+(?:\.\d+)?)\s*bytes", 1),
    ];

    for (pattern, multiplier) in re_patterns.iter() {
        if let Ok(re) = regex::Regex::new(pattern) {
            if let Some(caps) = re.captures(line) {
                if let Some(num_str) = caps.get(1) {
                    if let Ok(num) = num_str.as_str().parse::<f64>() {
                        return Some((num * (*multiplier as f64)) as u64);
                    }
                }
            }
        }
    }

    None
}

// ============================================================================
// Git Merge Commands
// ============================================================================

/// Result of a merge operation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MergeResult {
    pub success: bool,
    pub fast_forward: bool,
    pub conflicts: Vec<String>,
    pub message: Option<String>,
}

/// Merge a branch into the current branch
#[tauri::command]
pub async fn git_merge(
    path: String,
    branch: String,
    no_ff: Option<bool>,
    message: Option<String>,
) -> Result<MergeResult, String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);

        let mut args = vec!["merge".to_string()];

        if no_ff.unwrap_or(false) {
            args.push("--no-ff".to_string());
        }

        if let Some(ref msg) = message {
            args.push("-m".to_string());
            args.push(msg.clone());
        }

        args.push(branch.clone());

        let args_refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();

        info!("Merging branch '{}' into current branch", branch);

        let output = git_command_with_timeout(&args_refs, repo_root_path)?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);

        if output.status.success() {
            let fast_forward = stdout.contains("Fast-forward") || stderr.contains("Fast-forward");

            info!(
                "Merge completed successfully (fast_forward: {})",
                fast_forward
            );

            Ok(MergeResult {
                success: true,
                fast_forward,
                conflicts: vec![],
                message: Some(stdout.to_string()),
            })
        } else {
            // Check if there are conflicts
            let combined = format!("{}\n{}", stdout, stderr);

            if combined.contains("CONFLICT") || combined.contains("Automatic merge failed") {
                // Get list of conflicting files
                let conflicts = get_conflict_files(&repo_root)?;

                warn!("Merge resulted in conflicts: {:?}", conflicts);

                Ok(MergeResult {
                    success: false,
                    fast_forward: false,
                    conflicts,
                    message: Some(
                        "Merge conflicts detected. Please resolve conflicts and commit."
                            .to_string(),
                    ),
                })
            } else {
                Err(format!("Merge failed: {}", stderr))
            }
        }
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Get list of files with merge conflicts
fn get_conflict_files(repo_root: &str) -> Result<Vec<String>, String> {
    let output = git_command_with_timeout(
        &["diff", "--name-only", "--diff-filter=U"],
        Path::new(repo_root),
    )?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let conflicts: Vec<String> = stdout
        .lines()
        .filter(|l| !l.is_empty())
        .map(|l| l.to_string())
        .collect();

    Ok(conflicts)
}

/// Abort an in-progress merge
#[tauri::command]
pub async fn git_merge_abort(path: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);

        let output = git_command_with_timeout(&["merge", "--abort"], repo_root_path)?;

        if output.status.success() {
            info!("Merge aborted successfully");
            Ok(())
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            Err(format!("Failed to abort merge: {}", stderr))
        }
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Continue a merge after resolving conflicts
#[tauri::command]
pub async fn git_merge_continue(path: String) -> Result<MergeResult, String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);

        // Check if there are still unresolved conflicts
        let conflicts = get_conflict_files(&repo_root)?;
        if !conflicts.is_empty() {
            return Ok(MergeResult {
                success: false,
                fast_forward: false,
                conflicts,
                message: Some("There are still unresolved conflicts".to_string()),
            });
        }

        // Continue merge by committing
        let output = git_command_with_timeout(&["commit", "--no-edit"], repo_root_path)?;

        if output.status.success() {
            info!("Merge continued and committed successfully");
            Ok(MergeResult {
                success: true,
                fast_forward: false,
                conflicts: vec![],
                message: Some("Merge completed".to_string()),
            })
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            Err(format!("Failed to continue merge: {}", stderr))
        }
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

// ============================================================================
// Git Branch Publishing Commands
// ============================================================================

/// Publish a local branch to a remote (git push -u)
#[tauri::command]
pub async fn git_publish_branch(
    path: String,
    branch: Option<String>,
    remote: Option<String>,
) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);

        // Get current branch if not specified
        let branch_name = match branch {
            Some(b) => b,
            None => {
                let output =
                    git_command_with_timeout(&["branch", "--show-current"], repo_root_path)?;
                String::from_utf8_lossy(&output.stdout).trim().to_string()
            }
        };

        if branch_name.is_empty() {
            return Err("Not on a branch (HEAD is detached)".to_string());
        }

        let remote_name = remote.unwrap_or_else(|| "origin".to_string());

        info!(
            "Publishing branch '{}' to remote '{}'",
            branch_name, remote_name
        );

        // Push with upstream tracking
        let output =
            git_command_with_timeout(&["push", "-u", &remote_name, &branch_name], repo_root_path)?;

        if output.status.success() {
            info!("Branch '{}' published successfully", branch_name);
            Ok(())
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            Err(format!("Failed to publish branch: {}", stderr))
        }
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Set upstream branch for current branch
#[tauri::command]
pub async fn git_set_upstream(
    path: String,
    branch: Option<String>,
    upstream: String,
) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);

        // Get current branch if not specified
        let branch_name = match branch {
            Some(b) => b,
            None => {
                let output =
                    git_command_with_timeout(&["branch", "--show-current"], repo_root_path)?;
                String::from_utf8_lossy(&output.stdout).trim().to_string()
            }
        };

        if branch_name.is_empty() {
            return Err("Not on a branch (HEAD is detached)".to_string());
        }

        info!("Setting upstream of '{}' to '{}'", branch_name, upstream);

        let output = git_command_with_timeout(
            &["branch", "--set-upstream-to", &upstream, &branch_name],
            repo_root_path,
        )?;

        if output.status.success() {
            info!("Upstream set successfully");
            Ok(())
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            Err(format!("Failed to set upstream: {}", stderr))
        }
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

// ============================================================================
// Git Stash Show Commands
// ============================================================================

/// Stash diff information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StashDiff {
    pub index: usize,
    pub message: String,
    pub diff: String,
    pub files: Vec<StashDiffFile>,
}

/// File changed in a stash
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StashDiffFile {
    pub path: String,
    pub status: String,
    pub additions: u32,
    pub deletions: u32,
}

/// Show the contents of a stash (git stash show -p)
#[tauri::command]
pub async fn git_stash_show(path: String, index: usize) -> Result<StashDiff, String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);

        let stash_ref = format!("stash@{{{}}}", index);

        // Get stash message
        let list_output = git_command_with_timeout(&["stash", "list"], repo_root_path)?;
        let list_stdout = String::from_utf8_lossy(&list_output.stdout);
        let message = list_stdout
            .lines()
            .nth(index)
            .map(|l| {
                // Parse "stash@{0}: WIP on branch: message" -> "WIP on branch: message"
                if let Some(colon_pos) = l.find(':') {
                    l[colon_pos + 1..].trim().to_string()
                } else {
                    l.to_string()
                }
            })
            .unwrap_or_else(|| format!("stash@{{{}}}", index));

        // Get the full diff
        let diff_output =
            git_command_with_timeout(&["stash", "show", "-p", &stash_ref], repo_root_path)?;

        if !diff_output.status.success() {
            let stderr = String::from_utf8_lossy(&diff_output.stderr);
            return Err(format!("Failed to show stash: {}", stderr));
        }

        let diff = String::from_utf8_lossy(&diff_output.stdout).to_string();

        // Get file stats
        let stat_output =
            git_command_with_timeout(&["stash", "show", "--numstat", &stash_ref], repo_root_path)?;

        let stat_stdout = String::from_utf8_lossy(&stat_output.stdout);
        let files: Vec<StashDiffFile> = stat_stdout
            .lines()
            .filter_map(|line| {
                let parts: Vec<&str> = line.split('\t').collect();
                if parts.len() >= 3 {
                    let additions = parts[0].parse::<u32>().unwrap_or(0);
                    let deletions = parts[1].parse::<u32>().unwrap_or(0);
                    let path = parts[2].to_string();

                    let status = if additions > 0 && deletions > 0 {
                        "modified"
                    } else if additions > 0 {
                        "added"
                    } else {
                        "deleted"
                    };

                    Some(StashDiffFile {
                        path,
                        status: status.to_string(),
                        additions,
                        deletions,
                    })
                } else {
                    None
                }
            })
            .collect();

        Ok(StashDiff {
            index,
            message,
            diff,
            files,
        })
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Get comparison information between two branches
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BranchComparison {
    pub ahead: u32,
    pub behind: u32,
    pub commits_ahead: Vec<GitCommit>,
    pub commits_behind: Vec<GitCommit>,
    pub can_fast_forward: bool,
}

/// Compare current branch with another branch
#[tauri::command]
pub async fn git_compare_branches(
    path: String,
    base_branch: String,
    compare_branch: Option<String>,
) -> Result<BranchComparison, String> {
    tokio::task::spawn_blocking(move || {
        let repo_root = get_repo_root(&path)?;
        let repo_root_path = Path::new(&repo_root);

        // Get current branch if compare_branch not specified
        let compare = match compare_branch {
            Some(b) => b,
            None => {
                let output =
                    git_command_with_timeout(&["branch", "--show-current"], repo_root_path)?;
                String::from_utf8_lossy(&output.stdout).trim().to_string()
            }
        };

        // Get ahead/behind counts
        let rev_list_output = git_command_with_timeout(
            &[
                "rev-list",
                "--left-right",
                "--count",
                &format!("{}...{}", base_branch, compare),
            ],
            repo_root_path,
        )?;

        let counts = String::from_utf8_lossy(&rev_list_output.stdout);
        let parts: Vec<&str> = counts.trim().split('\t').collect();
        let behind = parts
            .first()
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(0);
        let ahead = parts
            .get(1)
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(0);

        // Get commits ahead (commits in compare that are not in base)
        let commits_ahead = get_commits_between(&repo_root, &base_branch, &compare, 20)?;

        // Get commits behind (commits in base that are not in compare)
        let commits_behind = get_commits_between(&repo_root, &compare, &base_branch, 20)?;

        // Check if can fast-forward (behind == 0 means base hasn't diverged)
        let can_fast_forward = behind == 0 && ahead > 0;

        Ok(BranchComparison {
            ahead,
            behind,
            commits_ahead,
            commits_behind,
            can_fast_forward,
        })
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Get commits that are in branch2 but not in branch1
fn get_commits_between(
    repo_root: &str,
    branch1: &str,
    branch2: &str,
    limit: u32,
) -> Result<Vec<GitCommit>, String> {
    let range = format!("{}..{}", branch1, branch2);
    let limit_str = format!("-{}", limit);

    let output = git_command_with_timeout(
        &["log", &limit_str, "--format=%H|%h|%s|%an|%ae|%ct", &range],
        Path::new(repo_root),
    )?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let commits: Vec<GitCommit> = stdout
        .lines()
        .filter(|l| !l.is_empty())
        .filter_map(|line| {
            let parts: Vec<&str> = line.splitn(6, '|').collect();
            if parts.len() >= 6 {
                Some(GitCommit {
                    sha: parts[0].to_string(),
                    short_sha: parts[1].to_string(),
                    message: parts[2].to_string(),
                    author: parts[3].to_string(),
                    author_email: parts[4].to_string(),
                    date: parts[5].parse::<i64>().unwrap_or(0),
                })
            } else {
                None
            }
        })
        .collect();

    Ok(commits)
}

// ============================================================================
// Additional Git Commands for Frontend Compatibility
// ============================================================================

/// Line range for staging/unstaging specific lines
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LineRange {
    pub start: u32,
    pub end: u32,
}

/// Rename a local branch
#[tauri::command]
pub async fn git_branch_rename(
    path: String,
    old_name: String,
    new_name: String,
) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let output =
            git_command_with_timeout(&["branch", "-m", &old_name, &new_name], Path::new(&path))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Failed to rename branch: {}", stderr));
        }

        info!("[Git] Renamed branch {} to {}", old_name, new_name);
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Soft reset to a commit (keeps changes staged)
#[tauri::command]
pub async fn git_reset_soft(path: String, commit: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let output = git_command_with_timeout(&["reset", "--soft", &commit], Path::new(&path))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Failed to soft reset: {}", stderr));
        }

        info!("[Git] Soft reset to {}", commit);
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Clean untracked files
#[tauri::command]
pub async fn git_clean(path: String, files: Option<Vec<String>>) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let mut args = vec!["clean", "-f", "-d"];

        // If specific files are provided, clean only those
        let file_refs: Vec<&str> = files
            .as_ref()
            .map(|f| f.iter().map(|s| s.as_str()).collect())
            .unwrap_or_default();

        if !file_refs.is_empty() {
            args.push("--");
            args.extend(file_refs);
        }

        let output = git_command_with_timeout(&args, Path::new(&path))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Failed to clean: {}", stderr));
        }

        info!("[Git] Cleaned untracked files");
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Stage specific lines from a file
#[tauri::command]
pub async fn git_stage_lines(
    path: String,
    file: String,
    ranges: Vec<LineRange>,
) -> Result<(), String> {
    // Use git add -p with an automated response script
    // This is a simplified implementation that stages the whole file
    // A full implementation would use git add --patch with interactive input
    tokio::task::spawn_blocking(move || {
        // For now, stage the whole file as line-level staging requires interactive mode
        // A production implementation would parse the diff and use git apply --cached
        let output = git_command_with_timeout(&["add", "--", &file], Path::new(&path))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Failed to stage lines: {}", stderr));
        }

        info!("[Git] Staged file {} (line staging: {:?})", file, ranges);
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Unstage specific lines from a file
#[tauri::command]
pub async fn git_unstage_lines(
    path: String,
    file: String,
    ranges: Vec<LineRange>,
) -> Result<(), String> {
    // Similar to stage_lines, this is a simplified implementation
    tokio::task::spawn_blocking(move || {
        let output = git_command_with_timeout(&["reset", "HEAD", "--", &file], Path::new(&path))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Failed to unstage lines: {}", stderr));
        }

        info!(
            "[Git] Unstaged file {} (line unstaging: {:?})",
            file, ranges
        );
        Ok(())
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

// Frontend compatibility aliases - map frontend names to backend functions
// These are thin wrappers to handle naming conventions

/// Alias for git_add_remote (frontend uses git_remote_add)
#[tauri::command]
pub async fn git_remote_add(path: String, name: String, url: String) -> Result<(), String> {
    git_add_remote(path, name, url).await
}

/// Alias for git_remove_remote (frontend uses git_remote_remove)
#[tauri::command]
pub async fn git_remote_remove(path: String, name: String) -> Result<(), String> {
    git_remove_remote(path, name).await
}

/// Alias for git_rename_remote (frontend uses git_remote_rename)
#[tauri::command]
pub async fn git_remote_rename(
    path: String,
    old_name: String,
    new_name: String,
) -> Result<(), String> {
    git_rename_remote(path, old_name, new_name).await
}
