//! File listing and search commands for @ mentions.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use tauri::State;
use tracing::{debug, info};

use crate::error::CommandError;
use crate::state::AppState;

/// Information about a file for @ mentions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileInfo {
    /// File path relative to project root
    pub path: String,
    /// File name only
    pub name: String,
    /// File extension if any
    pub extension: Option<String>,
    /// Whether it's a directory
    pub is_dir: bool,
}

/// List project files for @ mention autocomplete.
///
/// Uses git ls-files for git repos, falls back to directory listing.
/// Results are limited to prevent overwhelming the UI.
///
/// # Arguments
///
/// * `state` - Application state
/// * `session_id` - The session (to get cwd)
/// * `limit` - Maximum files to return (default 1000)
#[tauri::command]
pub async fn list_project_files(
    state: State<'_, AppState>,
    session_id: String,
    limit: Option<usize>,
) -> Result<Vec<FileInfo>, CommandError> {
    let limit = limit.unwrap_or(1000);
    info!(session_id = %session_id, limit = limit, "Listing project files");

    let cwd = get_session_cwd(&state, &session_id)?;

    // Try git ls-files first (fastest for git repos)
    let files = if is_git_repo(&cwd) {
        list_git_files(&cwd, limit)?
    } else {
        list_directory_files(&cwd, limit)?
    };

    debug!(session_id = %session_id, file_count = files.len(), "Files listed");
    Ok(files)
}

/// Fuzzy search files by name.
///
/// Returns files matching the query with fuzzy matching.
///
/// # Arguments
///
/// * `state` - Application state
/// * `session_id` - The session (to get cwd)
/// * `query` - Search query
/// * `limit` - Maximum results (default 20)
#[tauri::command]
pub async fn fuzzy_search_files(
    state: State<'_, AppState>,
    session_id: String,
    query: String,
    limit: Option<usize>,
) -> Result<Vec<FileInfo>, CommandError> {
    let limit = limit.unwrap_or(20);
    info!(session_id = %session_id, query = %query, limit = limit, "Fuzzy searching files");

    if query.is_empty() {
        return Ok(vec![]);
    }

    let cwd = get_session_cwd(&state, &session_id)?;
    let query_lower = query.to_lowercase();

    // Get all files
    let all_files = if is_git_repo(&cwd) {
        list_git_files(&cwd, 5000)?
    } else {
        list_directory_files(&cwd, 5000)?
    };

    // Score and sort by fuzzy match
    let mut scored: Vec<(FileInfo, i32)> = all_files
        .into_iter()
        .filter_map(|file| {
            let score = fuzzy_score(&file.path.to_lowercase(), &query_lower);
            if score > 0 { Some((file, score)) } else { None }
        })
        .collect();

    // Sort by score descending
    scored.sort_by(|a, b| b.1.cmp(&a.1));

    // Take top results
    let results: Vec<FileInfo> = scored.into_iter().take(limit).map(|(f, _)| f).collect();

    debug!(session_id = %session_id, result_count = results.len(), "Search complete");
    Ok(results)
}

// Helper functions

fn get_session_cwd(state: &State<'_, AppState>, session_id: &str) -> Result<PathBuf, CommandError> {
    let sessions = state.sessions.read();
    let managed = sessions
        .get(session_id)
        .ok_or_else(|| CommandError::SessionNotFound(session_id.to_string()))?;

    Ok(managed.info.cwd.clone())
}

fn is_git_repo(path: &Path) -> bool {
    path.join(".git").exists()
}

fn list_git_files(cwd: &Path, limit: usize) -> Result<Vec<FileInfo>, CommandError> {
    let output = Command::new("git")
        .args(["ls-files", "--cached", "--others", "--exclude-standard"])
        .current_dir(cwd)
        .output()
        .map_err(|e| CommandError::EngineError(format!("Failed to run git ls-files: {}", e)))?;

    if !output.status.success() {
        return list_directory_files(cwd, limit);
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let files: Vec<FileInfo> = stdout
        .lines()
        .take(limit)
        .map(|line| {
            let path = line.to_string();
            let name = Path::new(&path)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| path.clone());
            let extension = Path::new(&path)
                .extension()
                .map(|e| e.to_string_lossy().to_string());

            FileInfo {
                path,
                name,
                extension,
                is_dir: false,
            }
        })
        .collect();

    Ok(files)
}

fn list_directory_files(cwd: &Path, limit: usize) -> Result<Vec<FileInfo>, CommandError> {
    let mut files = Vec::new();
    let mut visited = HashSet::new();

    // Common directories to skip
    let skip_dirs: HashSet<&str> = [
        "node_modules",
        ".git",
        "target",
        "dist",
        "build",
        ".next",
        ".nuxt",
        "__pycache__",
        ".venv",
        "venv",
        ".idea",
        ".vscode",
        "coverage",
        ".cache",
    ]
    .into_iter()
    .collect();

    fn walk_dir(
        dir: &Path,
        base: &Path,
        files: &mut Vec<FileInfo>,
        visited: &mut HashSet<PathBuf>,
        skip_dirs: &HashSet<&str>,
        limit: usize,
    ) {
        if files.len() >= limit || visited.contains(dir) {
            return;
        }
        visited.insert(dir.to_path_buf());

        let entries = match std::fs::read_dir(dir) {
            Ok(e) => e,
            Err(_) => return,
        };

        for entry in entries.flatten() {
            if files.len() >= limit {
                break;
            }

            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();

            // Skip hidden and common non-source dirs
            if name.starts_with('.') {
                continue;
            }

            if path.is_dir() {
                if !skip_dirs.contains(name.as_str()) {
                    walk_dir(&path, base, files, visited, skip_dirs, limit);
                }
            } else {
                let relative = path.strip_prefix(base).unwrap_or(&path);
                let extension = path.extension().map(|e| e.to_string_lossy().to_string());

                files.push(FileInfo {
                    path: relative.to_string_lossy().to_string(),
                    name,
                    extension,
                    is_dir: false,
                });
            }
        }
    }

    walk_dir(cwd, cwd, &mut files, &mut visited, &skip_dirs, limit);
    Ok(files)
}

fn fuzzy_score(text: &str, query: &str) -> i32 {
    if text.is_empty() || query.is_empty() {
        return 0;
    }

    // Exact match gets highest score
    if text == query {
        return 1000;
    }

    // Contains exact query
    if text.contains(query) {
        let pos = text.find(query).unwrap_or(0);
        return 500 - pos as i32;
    }

    // Fuzzy match - all characters in order
    let mut query_chars = query.chars().peekable();
    let mut score = 0;
    let mut consecutive = 0;
    let mut last_match_pos = 0;

    for (i, c) in text.chars().enumerate() {
        if let Some(&qc) = query_chars.peek() {
            if c == qc {
                query_chars.next();

                // Bonus for consecutive matches
                if i == last_match_pos + 1 {
                    consecutive += 1;
                    score += 5 * consecutive;
                } else {
                    consecutive = 0;
                }

                // Bonus for matching at start or after separator
                if i == 0
                    || text
                        .chars()
                        .nth(i - 1)
                        .map(|c| c == '/' || c == '_' || c == '-')
                        .unwrap_or(false)
                {
                    score += 10;
                }

                score += 1;
                last_match_pos = i;
            }
        }
    }

    // All query chars must be matched
    if query_chars.peek().is_some() {
        return 0;
    }

    score
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_calculate_fuzzy_score() {
        assert!(fuzzy_score("hello", "hello") > fuzzy_score("hello", "hel"));
        assert!(fuzzy_score("hello", "hel") > fuzzy_score("hello", "hl"));
        assert_eq!(fuzzy_score("hello", "xyz"), 0);
    }

    #[test]
    fn should_serialize_file_info() {
        let file = FileInfo {
            path: "src/main.rs".to_string(),
            name: "main.rs".to_string(),
            extension: Some("rs".to_string()),
            is_dir: false,
        };
        let json = serde_json::to_string(&file).unwrap();
        assert!(json.contains("main.rs"));
        assert!(json.contains("src/main.rs"));
    }
}
