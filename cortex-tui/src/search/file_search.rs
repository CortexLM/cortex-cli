//! File search manager with debounce and cancellation support.
//!
//! This module provides asynchronous file search functionality for the `@filename`
//! autocomplete feature. It handles:
//!
//! - Debounced search to avoid excessive file system operations
//! - Cancellation of in-flight searches when the query changes
//! - Result limiting to maintain UI responsiveness
//!
//! ## Example
//!
//! ```rust,ignore
//! use cortex_tui::search::file_search::{FileSearchConfig, FileSearchManager};
//! use std::path::Path;
//!
//! let config = FileSearchConfig::default();
//! let (manager, mut rx) = FileSearchManager::new(config);
//!
//! // Start a search
//! manager.search("main.rs".to_string(), Path::new("/project"));
//!
//! // Receive results
//! while let Some(result) = rx.recv().await {
//!     for file_match in result.matches {
//!         println!("{}", file_match.relative_path);
//!     }
//! }
//! ```

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

// ============================================================
// CONFIGURATION
// ============================================================

/// Configuration for the file search manager.
#[derive(Debug, Clone)]
pub struct FileSearchConfig {
    /// Debounce duration before triggering search.
    /// Default: 100ms
    pub debounce: Duration,

    /// Maximum number of results to return.
    /// Default: 50
    pub max_results: usize,

    /// Whether to include hidden files (starting with '.').
    /// Default: false
    pub include_hidden: bool,

    /// Maximum depth to traverse directories.
    /// Default: None (unlimited)
    pub max_depth: Option<usize>,

    /// File extensions to include (empty = all).
    pub include_extensions: Vec<String>,

    /// Directory names to exclude.
    pub exclude_dirs: Vec<String>,
}

impl Default for FileSearchConfig {
    fn default() -> Self {
        Self {
            debounce: Duration::from_millis(100),
            max_results: 50,
            include_hidden: false,
            max_depth: None,
            include_extensions: Vec::new(),
            exclude_dirs: vec![
                "node_modules".to_string(),
                "target".to_string(),
                ".git".to_string(),
                "__pycache__".to_string(),
                "dist".to_string(),
                "build".to_string(),
                ".next".to_string(),
                "vendor".to_string(),
            ],
        }
    }
}

impl FileSearchConfig {
    /// Creates a new configuration with specified debounce and max results.
    pub fn new(debounce: Duration, max_results: usize) -> Self {
        Self {
            debounce,
            max_results,
            ..Default::default()
        }
    }

    /// Sets whether to include hidden files.
    pub fn with_hidden(mut self, include: bool) -> Self {
        self.include_hidden = include;
        self
    }

    /// Sets the maximum directory depth.
    pub fn with_max_depth(mut self, depth: usize) -> Self {
        self.max_depth = Some(depth);
        self
    }

    /// Sets file extensions to include.
    pub fn with_extensions(mut self, extensions: Vec<String>) -> Self {
        self.include_extensions = extensions;
        self
    }

    /// Sets directories to exclude.
    pub fn with_exclude_dirs(mut self, dirs: Vec<String>) -> Self {
        self.exclude_dirs = dirs;
        self
    }
}

// ============================================================
// SEARCH RESULT TYPES
// ============================================================

/// A single file match from a search.
#[derive(Debug, Clone)]
pub struct FileMatch {
    /// Absolute path to the file.
    pub path: PathBuf,

    /// Just the filename (e.g., "main.rs").
    pub filename: String,

    /// Path relative to the search root (e.g., "src/main.rs").
    pub relative_path: String,

    /// Fuzzy match score (higher is better).
    pub score: i64,

    /// Indices in filename that matched the query (for highlighting).
    pub match_indices: Vec<usize>,
}

impl FileMatch {
    /// Creates a new file match.
    pub fn new(path: PathBuf, relative_path: String, score: i64) -> Self {
        let filename = path
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();

        Self {
            path,
            filename,
            relative_path,
            score,
            match_indices: Vec::new(),
        }
    }

    /// Adds match indices for highlighting.
    pub fn with_indices(mut self, indices: Vec<usize>) -> Self {
        self.match_indices = indices;
        self
    }
}

/// Result of a file search operation.
#[derive(Debug, Clone)]
pub struct FileSearchResult {
    /// The query that was searched.
    pub query: String,

    /// Matching files, sorted by relevance.
    pub matches: Vec<FileMatch>,

    /// Whether the results were truncated due to max_results limit.
    pub truncated: bool,

    /// Total number of files scanned.
    pub files_scanned: usize,
}

impl FileSearchResult {
    /// Creates a new search result.
    pub fn new(
        query: String,
        matches: Vec<FileMatch>,
        truncated: bool,
        files_scanned: usize,
    ) -> Self {
        Self {
            query,
            matches,
            truncated,
            files_scanned,
        }
    }

    /// Creates an empty result for a cancelled search.
    pub fn cancelled(query: String) -> Self {
        Self {
            query,
            matches: Vec::new(),
            truncated: false,
            files_scanned: 0,
        }
    }
}

// ============================================================
// INTERNAL STATE
// ============================================================

/// Internal state for the search manager.
struct SearchState {
    /// The most recent query from the user.
    latest_query: String,

    /// Whether a search is currently scheduled (debounce timer running).
    is_search_scheduled: bool,

    /// Information about the currently running search, if any.
    active_search: Option<ActiveSearch>,
}

/// Information about an in-flight search.
struct ActiveSearch {
    /// The query being searched.
    query: String,

    /// Token to cancel this search.
    cancellation_token: Arc<AtomicBool>,
}

// ============================================================
// FILE SEARCH MANAGER
// ============================================================

/// Manages asynchronous file searches with debouncing and cancellation.
///
/// The manager ensures:
/// - Debounced search start to avoid excessive operations during typing
/// - At most one search is in-flight at any time
/// - Obsolete searches are cancelled when the query changes significantly
pub struct FileSearchManager {
    /// Search configuration.
    config: FileSearchConfig,

    /// Global cancellation token for shutdown.
    cancel_token: CancellationToken,

    /// Channel sender for search results.
    result_tx: mpsc::Sender<FileSearchResult>,

    /// Internal state protected by a mutex.
    state: Arc<Mutex<SearchState>>,

    /// Root directory for searches.
    search_dir: PathBuf,
}

impl FileSearchManager {
    /// Creates a new file search manager.
    ///
    /// Returns the manager and a receiver for search results.
    pub fn new(
        config: FileSearchConfig,
        search_dir: PathBuf,
    ) -> (Self, mpsc::Receiver<FileSearchResult>) {
        let (result_tx, result_rx) = mpsc::channel(16);

        let manager = Self {
            config,
            cancel_token: CancellationToken::new(),
            result_tx,
            state: Arc::new(Mutex::new(SearchState {
                latest_query: String::new(),
                is_search_scheduled: false,
                active_search: None,
            })),
            search_dir,
        };

        (manager, result_rx)
    }

    /// Updates the search directory.
    pub fn set_search_dir(&mut self, dir: PathBuf) {
        self.search_dir = dir;
    }

    /// Called when the user types a new query.
    ///
    /// This method:
    /// 1. Updates the latest query
    /// 2. Cancels obsolete in-flight searches
    /// 3. Schedules a new search after debounce
    pub fn on_query_change(&self, query: String) {
        let should_schedule = {
            let mut state = self.state.lock().expect("lock poisoned");

            if query == state.latest_query {
                return; // No change
            }

            state.latest_query = query.clone();

            // Cancel obsolete search if query changed significantly
            if let Some(ref active) = state.active_search {
                if !query.starts_with(&active.query) {
                    active.cancellation_token.store(true, Ordering::Relaxed);
                    state.active_search = None;
                }
            }

            // Schedule a new search if not already scheduled
            if !state.is_search_scheduled {
                state.is_search_scheduled = true;
                true
            } else {
                false
            }
        };

        if should_schedule {
            self.schedule_search();
        }
    }

    /// Start async search with debounce.
    ///
    /// This is the main entry point for triggering a search.
    pub async fn search(&self, query: String, cwd: &Path) {
        // Update internal search directory if different
        let search_dir = if cwd.is_absolute() {
            cwd.to_path_buf()
        } else {
            self.search_dir.join(cwd)
        };

        self.on_query_change(query);
        // The actual search is handled by schedule_search -> spawn_search
        let _ = search_dir; // Use in spawn_search via state
    }

    /// Cancel any pending search.
    pub fn cancel_pending(&self) {
        let mut state = self.state.lock().expect("lock poisoned");

        if let Some(ref active) = state.active_search {
            active.cancellation_token.store(true, Ordering::Relaxed);
        }
        state.active_search = None;
        state.is_search_scheduled = false;
    }

    /// Shuts down the search manager.
    pub fn shutdown(&self) {
        self.cancel_token.cancel();
        self.cancel_pending();
    }

    /// Schedules a search after the debounce period.
    fn schedule_search(&self) {
        let state = Arc::clone(&self.state);
        let config = self.config.clone();
        let search_dir = self.search_dir.clone();
        let result_tx = self.result_tx.clone();
        let global_cancel = self.cancel_token.clone();

        tokio::spawn(async move {
            // Wait for debounce period
            tokio::time::sleep(config.debounce).await;

            // Check if cancelled globally
            if global_cancel.is_cancelled() {
                return;
            }

            // Wait for any active search to complete
            loop {
                {
                    let state = state.lock().expect("lock poisoned");
                    if state.active_search.is_none() {
                        break;
                    }
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }

            // Get the query and start search
            let (query, cancellation_token) = {
                let mut state = state.lock().expect("lock poisoned");
                let query = state.latest_query.clone();
                let token = Arc::new(AtomicBool::new(false));

                state.is_search_scheduled = false;
                state.active_search = Some(ActiveSearch {
                    query: query.clone(),
                    cancellation_token: Arc::clone(&token),
                });

                (query, token)
            };

            // Perform the search
            let result =
                Self::perform_search(&query, &search_dir, &config, &cancellation_token).await;

            // Clear active search
            {
                let mut state = state.lock().expect("lock poisoned");
                if let Some(ref active) = state.active_search {
                    if Arc::ptr_eq(&active.cancellation_token, &cancellation_token) {
                        state.active_search = None;
                    }
                }
            }

            // Send result if not cancelled
            if !cancellation_token.load(Ordering::Relaxed) {
                let _ = result_tx.send(result).await;
            }
        });
    }

    /// Performs the actual file search.
    async fn perform_search(
        query: &str,
        search_dir: &Path,
        config: &FileSearchConfig,
        cancel_token: &AtomicBool,
    ) -> FileSearchResult {
        if query.is_empty() {
            return FileSearchResult::cancelled(query.to_string());
        }

        let mut matches = Vec::new();
        let mut files_scanned = 0;

        // Use walkdir to traverse the directory
        let walker = walkdir::WalkDir::new(search_dir)
            .follow_links(false)
            .into_iter()
            .filter_entry(|e| {
                let name = e.file_name().to_string_lossy();

                // Skip hidden files/dirs if not included
                if !config.include_hidden && name.starts_with('.') {
                    return false;
                }

                // Skip excluded directories
                if e.file_type().is_dir() {
                    return !config.exclude_dirs.iter().any(|d| name == *d);
                }

                true
            });

        for entry in walker {
            // Check cancellation
            if cancel_token.load(Ordering::Relaxed) {
                return FileSearchResult::cancelled(query.to_string());
            }

            let entry = match entry {
                Ok(e) => e,
                Err(_) => continue,
            };

            // Skip directories
            if entry.file_type().is_dir() {
                continue;
            }

            files_scanned += 1;

            let path = entry.path();
            let filename = match path.file_name() {
                Some(n) => n.to_string_lossy().to_string(),
                None => continue,
            };

            // Check extension filter
            if !config.include_extensions.is_empty() {
                if let Some(ext) = path.extension() {
                    let ext_str = ext.to_string_lossy().to_lowercase();
                    if !config
                        .include_extensions
                        .iter()
                        .any(|e| e.to_lowercase() == ext_str)
                    {
                        continue;
                    }
                } else {
                    continue; // No extension and extensions are required
                }
            }

            // Fuzzy match
            if let Some((score, indices)) = fuzzy_match_with_indices(&filename, query) {
                let relative_path = path
                    .strip_prefix(search_dir)
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_else(|_| filename.clone());

                let file_match =
                    FileMatch::new(path.to_path_buf(), relative_path, score).with_indices(indices);

                matches.push(file_match);
            }
        }

        // Sort by score (descending)
        matches.sort_by(|a, b| b.score.cmp(&a.score));

        // Truncate to max results
        let truncated = matches.len() > config.max_results;
        matches.truncate(config.max_results);

        FileSearchResult::new(query.to_string(), matches, truncated, files_scanned)
    }
}

// ============================================================
// FUZZY MATCHING
// ============================================================

/// Performs fuzzy matching of a query against a filename.
///
/// Returns the match score and indices of matching characters.
/// Higher scores indicate better matches.
pub fn fuzzy_match_with_indices(filename: &str, query: &str) -> Option<(i64, Vec<usize>)> {
    if query.is_empty() {
        return None;
    }

    let filename_lower = filename.to_lowercase();
    let query_lower = query.to_lowercase();

    // Exact match gets highest score
    if filename_lower == query_lower {
        return Some((1000, (0..filename.len()).collect()));
    }

    // Prefix match gets high score
    if filename_lower.starts_with(&query_lower) {
        let indices: Vec<usize> = (0..query.len()).collect();
        return Some((900 + query.len() as i64, indices));
    }

    // Contains match
    if let Some(pos) = filename_lower.find(&query_lower) {
        let indices: Vec<usize> = (pos..pos + query.len()).collect();
        return Some((800 - pos as i64, indices));
    }

    // Subsequence match (fuzzy)
    let mut query_idx = 0;
    let mut indices = Vec::new();
    let query_chars: Vec<char> = query_lower.chars().collect();
    let filename_chars: Vec<char> = filename_lower.chars().collect();

    for (i, fc) in filename_chars.iter().enumerate() {
        if query_idx < query_chars.len() && *fc == query_chars[query_idx] {
            indices.push(i);
            query_idx += 1;
        }
    }

    if query_idx == query_chars.len() {
        // Calculate score based on:
        // - Length of match (more chars = higher score)
        // - Compactness (consecutive matches = higher score)
        let mut score = 100i64;
        score += (query.len() * 10) as i64;

        // Bonus for consecutive matches
        for i in 1..indices.len() {
            if indices[i] == indices[i - 1] + 1 {
                score += 5;
            }
        }

        // Penalty for gaps
        if let (Some(&first), Some(&last)) = (indices.first(), indices.last()) {
            let span = last - first + 1;
            let gaps = span - indices.len();
            score -= (gaps * 3) as i64;
        }

        // Bonus for matching at start
        if indices.first() == Some(&0) {
            score += 20;
        }

        return Some((score, indices));
    }

    None
}

/// Simple fuzzy match without indices (for filtering).
pub fn fuzzy_match(filename: &str, query: &str) -> bool {
    fuzzy_match_with_indices(filename, query).is_some()
}

// ============================================================
// TESTS
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fuzzy_match_exact() {
        let result = fuzzy_match_with_indices("main.rs", "main.rs");
        assert!(result.is_some());
        let (score, _) = result.unwrap();
        assert_eq!(score, 1000);
    }

    #[test]
    fn test_fuzzy_match_prefix() {
        let result = fuzzy_match_with_indices("main.rs", "main");
        assert!(result.is_some());
        let (score, indices) = result.unwrap();
        assert!(score > 800);
        assert_eq!(indices, vec![0, 1, 2, 3]);
    }

    #[test]
    fn test_fuzzy_match_contains() {
        let result = fuzzy_match_with_indices("test_main.rs", "main");
        assert!(result.is_some());
        let (score, _) = result.unwrap();
        assert!(score > 700);
    }

    #[test]
    fn test_fuzzy_match_subsequence() {
        let result = fuzzy_match_with_indices("main.rs", "mrs");
        assert!(result.is_some());
        let (score, indices) = result.unwrap();
        assert!(score > 0);
        assert_eq!(indices.len(), 3);
    }

    #[test]
    fn test_fuzzy_match_no_match() {
        let result = fuzzy_match_with_indices("main.rs", "xyz");
        assert!(result.is_none());
    }

    #[test]
    fn test_fuzzy_match_case_insensitive() {
        let result = fuzzy_match_with_indices("Main.RS", "main.rs");
        assert!(result.is_some());
        let (score, _) = result.unwrap();
        assert_eq!(score, 1000);
    }

    #[test]
    fn test_config_default() {
        let config = FileSearchConfig::default();
        assert_eq!(config.debounce, Duration::from_millis(100));
        assert_eq!(config.max_results, 50);
        assert!(!config.include_hidden);
    }

    #[test]
    fn test_file_match_creation() {
        let file_match = FileMatch::new(
            PathBuf::from("/project/src/main.rs"),
            "src/main.rs".to_string(),
            500,
        );

        assert_eq!(file_match.filename, "main.rs");
        assert_eq!(file_match.relative_path, "src/main.rs");
        assert_eq!(file_match.score, 500);
    }

    #[test]
    fn test_search_result_cancelled() {
        let result = FileSearchResult::cancelled("test".to_string());
        assert_eq!(result.query, "test");
        assert!(result.matches.is_empty());
        assert!(!result.truncated);
    }
}
