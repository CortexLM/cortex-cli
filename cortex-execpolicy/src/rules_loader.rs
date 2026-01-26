//! Rules loader for discovering and loading policy rules from the filesystem.
//!
//! This module handles:
//! - Discovering rules files from multiple search paths
//! - Loading and merging rules from multiple sources
//! - Watching for file changes (optional)

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use thiserror::Error;

use crate::rules_parser::{ParseError, PrefixRule, RulesParser};

// ============================================================================
// Error Types
// ============================================================================

/// Errors that can occur during rules loading.
#[derive(Debug, Error)]
pub enum LoadError {
    /// IO error
    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),

    /// Parse error in a rules file
    #[error("parse error in {path}: {error}")]
    ParseError {
        path: PathBuf,
        #[source]
        error: ParseError,
    },

    /// No rules files found
    #[error("no rules files found in search paths")]
    NoRulesFound,

    /// Configuration error
    #[error("configuration error: {0}")]
    ConfigError(String),
}

// ============================================================================
// Rules Loader
// ============================================================================

/// Configuration for the rules loader.
#[derive(Debug, Clone)]
pub struct RulesLoaderConfig {
    /// Search paths for rules files (in priority order)
    pub search_paths: Vec<PathBuf>,

    /// File extensions to recognize as rules files
    pub extensions: Vec<String>,

    /// Whether to fail if no rules are found
    pub require_rules: bool,

    /// Whether to continue loading if one file fails
    pub continue_on_error: bool,
}

impl Default for RulesLoaderConfig {
    fn default() -> Self {
        Self {
            search_paths: Self::default_search_paths(),
            extensions: vec!["rules".to_string(), "star".to_string()],
            require_rules: false,
            continue_on_error: true,
        }
    }
}

impl RulesLoaderConfig {
    /// Get the default search paths for rules files.
    pub fn default_search_paths() -> Vec<PathBuf> {
        let mut paths = Vec::new();

        // User config directory: ~/.cortex/rules/
        if let Some(home) = dirs::home_dir() {
            paths.push(home.join(".cortex").join("rules"));
        }

        // XDG config directory (Linux)
        if let Some(config) = dirs::config_dir() {
            paths.push(config.join("cortex").join("rules"));
        }

        // Project-local rules: .cortex/rules/
        paths.push(PathBuf::from(".cortex").join("rules"));

        // Current directory rules
        paths.push(PathBuf::from("."));

        paths
    }

    /// Create a config with custom search paths.
    pub fn with_search_paths(mut self, paths: Vec<PathBuf>) -> Self {
        self.search_paths = paths;
        self
    }

    /// Add a search path.
    pub fn add_search_path(mut self, path: impl Into<PathBuf>) -> Self {
        self.search_paths.push(path.into());
        self
    }

    /// Set file extensions to recognize.
    pub fn with_extensions(mut self, extensions: Vec<String>) -> Self {
        self.extensions = extensions;
        self
    }

    /// Set whether to require at least one rules file.
    pub fn require_rules(mut self, require: bool) -> Self {
        self.require_rules = require;
        self
    }

    /// Set whether to continue loading on parse errors.
    pub fn continue_on_error(mut self, continue_on_error: bool) -> Self {
        self.continue_on_error = continue_on_error;
        self
    }
}

/// Loader for policy rules from the filesystem.
pub struct RulesLoader {
    config: RulesLoaderConfig,
}

impl Default for RulesLoader {
    fn default() -> Self {
        Self::new()
    }
}

impl RulesLoader {
    /// Create a new rules loader with default configuration.
    pub fn new() -> Self {
        Self {
            config: RulesLoaderConfig::default(),
        }
    }

    /// Create a new rules loader with custom configuration.
    pub fn with_config(config: RulesLoaderConfig) -> Self {
        Self { config }
    }

    /// Create a rules loader with specific search paths.
    pub fn with_search_paths(paths: Vec<PathBuf>) -> Self {
        Self {
            config: RulesLoaderConfig::default().with_search_paths(paths),
        }
    }

    /// Get the search paths.
    pub fn search_paths(&self) -> &[PathBuf] {
        &self.config.search_paths
    }

    /// Discover all rules files in the search paths.
    pub fn discover_rules_files(&self) -> Vec<PathBuf> {
        let mut files = Vec::new();

        for search_path in &self.config.search_paths {
            if !search_path.exists() {
                continue;
            }

            if search_path.is_file() {
                // Direct file path
                files.push(search_path.clone());
            } else if search_path.is_dir() {
                // Scan directory for rules files
                if let Ok(entries) = std::fs::read_dir(search_path) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if self.is_rules_file(&path) {
                            files.push(path);
                        }
                    }
                }
            }
        }

        // Sort for deterministic ordering
        files.sort();
        files
    }

    /// Check if a path is a recognized rules file.
    fn is_rules_file(&self, path: &Path) -> bool {
        if !path.is_file() {
            return false;
        }

        if let Some(ext) = path.extension() {
            let ext_str = ext.to_string_lossy().to_lowercase();
            self.config.extensions.iter().any(|e| e == &ext_str)
        } else {
            false
        }
    }

    /// Load all rules from the search paths.
    pub fn load_all_rules(&self) -> Result<LoadedRules, LoadError> {
        let files = self.discover_rules_files();

        if files.is_empty() && self.config.require_rules {
            return Err(LoadError::NoRulesFound);
        }

        let mut all_rules = Vec::new();
        let mut errors = Vec::new();
        let mut loaded_files = Vec::new();

        for file_path in files {
            match self.load_rules_file(&file_path) {
                Ok(rules) => {
                    loaded_files.push(file_path);
                    all_rules.extend(rules);
                }
                Err(e) => {
                    if self.config.continue_on_error {
                        errors.push((file_path, e));
                    } else {
                        return Err(e);
                    }
                }
            }
        }

        Ok(LoadedRules {
            rules: all_rules,
            loaded_files,
            errors,
        })
    }

    /// Load rules from a specific file.
    pub fn load_rules_file(&self, path: &Path) -> Result<Vec<PrefixRule>, LoadError> {
        RulesParser::parse_rules_file(path).map_err(|e| LoadError::ParseError {
            path: path.to_path_buf(),
            error: e,
        })
    }

    /// Load rules from multiple specific files.
    pub fn load_rules_files(&self, paths: &[PathBuf]) -> Result<LoadedRules, LoadError> {
        let mut all_rules = Vec::new();
        let mut errors = Vec::new();
        let mut loaded_files = Vec::new();

        for file_path in paths {
            match self.load_rules_file(file_path) {
                Ok(rules) => {
                    loaded_files.push(file_path.clone());
                    all_rules.extend(rules);
                }
                Err(e) => {
                    if self.config.continue_on_error {
                        errors.push((file_path.clone(), e));
                    } else {
                        return Err(e);
                    }
                }
            }
        }

        Ok(LoadedRules {
            rules: all_rules,
            loaded_files,
            errors,
        })
    }

    /// Create a file watcher for rules changes.
    ///
    /// Note: Requires the `notify` crate feature to be enabled.
    #[cfg(feature = "watch")]
    pub fn watch_for_changes<F>(&self, callback: F) -> Result<RulesWatcher, LoadError>
    where
        F: Fn(RulesChangeEvent) + Send + 'static,
    {
        RulesWatcher::new(self.config.search_paths.clone(), callback)
    }
}

/// Result of loading rules.
#[derive(Debug)]
pub struct LoadedRules {
    /// Successfully loaded rules
    pub rules: Vec<PrefixRule>,

    /// Files that were successfully loaded
    pub loaded_files: Vec<PathBuf>,

    /// Errors that occurred (if continue_on_error was true)
    pub errors: Vec<(PathBuf, LoadError)>,
}

impl LoadedRules {
    /// Check if there were any errors during loading.
    pub fn has_errors(&self) -> bool {
        !self.errors.is_empty()
    }

    /// Get the total number of rules loaded.
    pub fn rule_count(&self) -> usize {
        self.rules.len()
    }

    /// Check if any rules were loaded.
    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }
}

// ============================================================================
// Rules Index (for efficient lookup)
// ============================================================================

/// Index for efficient rule lookup by program name.
#[derive(Debug, Clone)]
pub struct RulesIndex {
    /// Rules indexed by first token (program name)
    by_program: HashMap<String, Vec<Arc<PrefixRule>>>,

    /// All rules (for iteration)
    all_rules: Vec<Arc<PrefixRule>>,
}

impl RulesIndex {
    /// Create a new empty index.
    pub fn new() -> Self {
        Self {
            by_program: HashMap::new(),
            all_rules: Vec::new(),
        }
    }

    /// Create an index from a list of rules.
    pub fn from_rules(rules: Vec<PrefixRule>) -> Self {
        let mut index = Self::new();
        for rule in rules {
            index.add_rule(rule);
        }
        index
    }

    /// Add a rule to the index.
    pub fn add_rule(&mut self, rule: PrefixRule) {
        let arc_rule = Arc::new(rule);

        // Get all possible program names (first token alternatives)
        if let Some(first_token) = arc_rule.pattern.first() {
            for prog in first_token.alternatives() {
                self.by_program
                    .entry(prog.clone())
                    .or_default()
                    .push(arc_rule.clone());
            }
        }

        self.all_rules.push(arc_rule);
    }

    /// Get rules for a specific program.
    pub fn rules_for_program(&self, program: &str) -> &[Arc<PrefixRule>] {
        self.by_program
            .get(program)
            .map(|v| v.as_slice())
            .unwrap_or(&[])
    }

    /// Get all rules.
    pub fn all_rules(&self) -> &[Arc<PrefixRule>] {
        &self.all_rules
    }

    /// Get the total number of rules.
    pub fn len(&self) -> usize {
        self.all_rules.len()
    }

    /// Check if the index is empty.
    pub fn is_empty(&self) -> bool {
        self.all_rules.is_empty()
    }

    /// Merge another index into this one.
    pub fn merge(&mut self, other: RulesIndex) {
        for rule in other.all_rules {
            let rule_owned = (*rule).clone();
            self.add_rule(rule_owned);
        }
    }
}

impl Default for RulesIndex {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// File Watching (optional feature)
// ============================================================================

/// Event types for rules file changes.
#[derive(Debug, Clone)]
pub enum RulesChangeEvent {
    /// A rules file was created
    Created(PathBuf),
    /// A rules file was modified
    Modified(PathBuf),
    /// A rules file was deleted
    Deleted(PathBuf),
    /// An error occurred during watching
    Error(String),
}

/// Watcher for rules file changes.
#[cfg(feature = "watch")]
pub struct RulesWatcher {
    _watcher: notify::RecommendedWatcher,
}

#[cfg(feature = "watch")]
impl RulesWatcher {
    /// Create a new file watcher.
    pub fn new<F>(paths: Vec<PathBuf>, callback: F) -> Result<Self, LoadError>
    where
        F: Fn(RulesChangeEvent) + Send + 'static,
    {
        use notify::{Config, RecommendedWatcher, RecursiveMode, Watcher};

        let mut watcher = RecommendedWatcher::new(
            move |res: Result<notify::Event, notify::Error>| {
                let event = match res {
                    Ok(event) => {
                        use notify::EventKind;
                        match event.kind {
                            EventKind::Create(_) => event
                                .paths
                                .first()
                                .map(|p| RulesChangeEvent::Created(p.clone())),
                            EventKind::Modify(_) => event
                                .paths
                                .first()
                                .map(|p| RulesChangeEvent::Modified(p.clone())),
                            EventKind::Remove(_) => event
                                .paths
                                .first()
                                .map(|p| RulesChangeEvent::Deleted(p.clone())),
                            _ => None,
                        }
                    }
                    Err(e) => Some(RulesChangeEvent::Error(e.to_string())),
                };

                if let Some(event) = event {
                    callback(event);
                }
            },
            Config::default(),
        )
        .map_err(|e| LoadError::ConfigError(format!("failed to create watcher: {e}")))?;

        for path in &paths {
            if path.exists() {
                watcher
                    .watch(path, RecursiveMode::NonRecursive)
                    .map_err(|e| {
                        LoadError::ConfigError(format!("failed to watch {}: {e}", path.display()))
                    })?;
            }
        }

        Ok(Self { _watcher: watcher })
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn test_default_config() {
        let config = RulesLoaderConfig::default();
        assert!(!config.search_paths.is_empty());
        assert!(config.extensions.contains(&"rules".to_string()));
    }

    #[test]
    fn test_discover_rules_files() {
        let dir = tempdir().unwrap();
        let rules_file = dir.path().join("test.rules");
        fs::write(&rules_file, "# empty").unwrap();

        let loader = RulesLoader::with_search_paths(vec![dir.path().to_path_buf()]);
        let files = loader.discover_rules_files();

        assert_eq!(files.len(), 1);
        assert_eq!(files[0], rules_file);
    }

    #[test]
    fn test_load_rules_file() {
        let dir = tempdir().unwrap();
        let rules_file = dir.path().join("test.rules");
        fs::write(
            &rules_file,
            r#"
prefix_rule(
    pattern=["git", "status"],
    decision="allow",
    justification="Safe read-only operation"
)
"#,
        )
        .unwrap();

        let loader = RulesLoader::new();
        let rules = loader.load_rules_file(&rules_file).unwrap();

        assert_eq!(rules.len(), 1);
    }

    #[test]
    fn test_rules_index() {
        use crate::rules_parser::{Decision, PatternToken};

        let mut index = RulesIndex::new();

        let rule = PrefixRule {
            pattern: vec![
                PatternToken::Literal("git".to_string()),
                PatternToken::Literal("status".to_string()),
            ],
            decision: Decision::Allow,
            justification: String::new(),
            match_patterns: vec![],
            not_match_patterns: vec![],
        };

        index.add_rule(rule);

        assert_eq!(index.len(), 1);
        assert_eq!(index.rules_for_program("git").len(), 1);
        assert_eq!(index.rules_for_program("hg").len(), 0);
    }

    #[test]
    fn test_loaded_rules() {
        let loaded = LoadedRules {
            rules: vec![],
            loaded_files: vec![],
            errors: vec![],
        };

        assert!(!loaded.has_errors());
        assert!(loaded.is_empty());
    }
}
