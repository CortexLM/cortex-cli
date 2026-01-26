//! Project-level documentation discovery.
//!
//! Project-level documentation is primarily stored in files named `AGENTS.md`.
//! Additional fallback filenames can be configured via `project_doc_fallback_filenames`.
//! We include the concatenation of all files found along the path from the
//! repository root to the current working directory as follows:
//!
//! 1.  Determine the Git repository root by walking upwards from the current
//!     working directory until a `.git` directory or file is found. If no Git
//!     root is found, only the current working directory is considered.
//! 2.  Collect every `AGENTS.md` found from the repository root down to the
//!     current working directory (inclusive) and concatenate their contents in
//!     that order.
//! 3.  We do **not** walk past the Git root.

use std::io;
use std::path::{Path, PathBuf};
use tokio::io::AsyncReadExt;
use tracing::{error, warn};

/// Default filename scanned for project-level docs.
pub const DEFAULT_PROJECT_DOC_FILENAME: &str = "AGENTS.md";

/// Preferred local override for project-level docs.
pub const LOCAL_PROJECT_DOC_FILENAME: &str = "AGENTS.override.md";

/// When multiple project docs are present, they will be concatenated with this separator.
const PROJECT_DOC_SEPARATOR: &str = "\n\n";

/// Configuration for project documentation discovery.
#[derive(Debug, Clone)]
pub struct ProjectDocConfig {
    /// Maximum bytes to read from all project docs combined.
    pub max_bytes: usize,
    /// Current working directory to start search from.
    pub cwd: PathBuf,
    /// List of filenames to search for (in priority order).
    pub filenames: Vec<String>,
    /// Additional fallback filenames.
    pub fallback_filenames: Vec<String>,
}

impl Default for ProjectDocConfig {
    fn default() -> Self {
        Self {
            max_bytes: 32 * 1024, // 32KB default
            cwd: std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
            filenames: vec![
                LOCAL_PROJECT_DOC_FILENAME.to_string(),
                DEFAULT_PROJECT_DOC_FILENAME.to_string(),
            ],
            fallback_filenames: Vec::new(),
        }
    }
}

impl ProjectDocConfig {
    /// Create a new config with specified working directory.
    pub fn new(cwd: impl Into<PathBuf>) -> Self {
        Self {
            cwd: cwd.into(),
            ..Default::default()
        }
    }

    /// Set maximum bytes to read.
    pub fn max_bytes(mut self, max_bytes: usize) -> Self {
        self.max_bytes = max_bytes;
        self
    }

    /// Add fallback filenames.
    pub fn fallback_filenames(mut self, filenames: Vec<String>) -> Self {
        self.fallback_filenames = filenames;
        self
    }

    /// Get all candidate filenames in priority order.
    fn candidate_filenames(&self) -> Vec<&str> {
        let mut names: Vec<&str> = Vec::with_capacity(
            self.filenames.len() + self.fallback_filenames.len(),
        );
        
        // Primary filenames first
        for filename in &self.filenames {
            if !filename.is_empty() && !names.contains(&filename.as_str()) {
                names.push(filename.as_str());
            }
        }
        
        // Then fallback filenames
        for filename in &self.fallback_filenames {
            if !filename.is_empty() && !names.contains(&filename.as_str()) {
                names.push(filename.as_str());
            }
        }
        
        names
    }
}

/// Find the Git repository root by walking upwards from the given path.
///
/// Returns `None` if no `.git` directory or file is found.
pub fn find_git_root(start: &Path) -> Option<PathBuf> {
    let mut current = if start.is_absolute() {
        start.to_path_buf()
    } else {
        std::env::current_dir().ok()?.join(start)
    };

    // Canonicalize if possible
    if let Ok(canonical) = dunce::canonicalize(&current) {
        current = canonical;
    }

    loop {
        let git_marker = current.join(".git");
        match std::fs::metadata(&git_marker) {
            Ok(_) => return Some(current),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(_) => return None, // Unexpected error, bail out
        }

        match current.parent() {
            Some(parent) => current = parent.to_path_buf(),
            None => return None, // Reached filesystem root
        }
    }
}

/// Discover all AGENTS.md files from the Git root to the current working directory.
///
/// The returned paths are ordered from root to cwd (inclusive).
/// Only one file per directory is returned (using priority order from config).
pub fn discover_project_doc_paths(config: &ProjectDocConfig) -> io::Result<Vec<PathBuf>> {
    let mut dir = config.cwd.clone();
    
    // Canonicalize if possible
    if let Ok(canonical) = dunce::canonicalize(&dir) {
        dir = canonical;
    }

    // Build chain from cwd upwards and detect git root.
    let mut chain: Vec<PathBuf> = vec![dir.clone()];
    let mut git_root: Option<PathBuf> = None;
    let mut cursor = dir;
    
    while let Some(parent) = cursor.parent() {
        let git_marker = cursor.join(".git");
        let git_exists = match std::fs::metadata(&git_marker) {
            Ok(_) => true,
            Err(e) if e.kind() == io::ErrorKind::NotFound => false,
            Err(e) => return Err(e),
        };

        if git_exists {
            git_root = Some(cursor.clone());
            break;
        }

        chain.push(parent.to_path_buf());
        cursor = parent.to_path_buf();
    }

    // Determine search directories (from root to cwd)
    let search_dirs: Vec<PathBuf> = if let Some(root) = git_root {
        let mut dirs: Vec<PathBuf> = Vec::new();
        let mut saw_root = false;
        for p in chain.iter().rev() {
            if !saw_root {
                if p == &root {
                    saw_root = true;
                } else {
                    continue;
                }
            }
            dirs.push(p.clone());
        }
        dirs
    } else {
        // No git root found, only search cwd
        vec![config.cwd.clone()]
    };

    let mut found: Vec<PathBuf> = Vec::new();
    let candidate_filenames = config.candidate_filenames();
    
    for dir in search_dirs {
        // Only pick the first matching file per directory (by priority)
        for name in &candidate_filenames {
            let candidate = dir.join(name);
            match std::fs::symlink_metadata(&candidate) {
                Ok(md) => {
                    let ft = md.file_type();
                    // Allow regular files and symlinks
                    if ft.is_file() || ft.is_symlink() {
                        found.push(candidate);
                        break; // Only one file per directory
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                Err(e) => return Err(e),
            }
        }
    }

    Ok(found)
}

/// Read and concatenate all project documentation files.
///
/// Returns `Ok(Some(contents))` with the concatenated docs, or `Ok(None)` if none found.
/// The total size is limited by `config.max_bytes`.
pub async fn read_project_docs(config: &ProjectDocConfig) -> io::Result<Option<String>> {
    if config.max_bytes == 0 {
        return Ok(None);
    }

    let paths = discover_project_doc_paths(config)?;
    if paths.is_empty() {
        return Ok(None);
    }

    let mut remaining: u64 = config.max_bytes as u64;
    let mut parts: Vec<String> = Vec::new();

    for path in paths {
        if remaining == 0 {
            break;
        }

        let file = match tokio::fs::File::open(&path).await {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        };

        let size = file.metadata().await?.len();
        let mut reader = tokio::io::BufReader::new(file).take(remaining);
        let mut data: Vec<u8> = Vec::new();
        reader.read_to_end(&mut data).await?;

        if size > remaining {
            warn!(
                "Project doc `{}` exceeds remaining budget ({} bytes) - truncating.",
                path.display(),
                remaining,
            );
        }

        let text = String::from_utf8_lossy(&data).to_string();
        if !text.trim().is_empty() {
            parts.push(text);
            remaining = remaining.saturating_sub(data.len() as u64);
        }
    }

    if parts.is_empty() {
        Ok(None)
    } else {
        Ok(Some(parts.join(PROJECT_DOC_SEPARATOR)))
    }
}

/// Synchronous version of `read_project_docs` for contexts where async is not available.
pub fn read_project_docs_sync(config: &ProjectDocConfig) -> io::Result<Option<String>> {
    use std::io::Read;

    if config.max_bytes == 0 {
        return Ok(None);
    }

    let paths = discover_project_doc_paths(config)?;
    if paths.is_empty() {
        return Ok(None);
    }

    let mut remaining = config.max_bytes;
    let mut parts: Vec<String> = Vec::new();

    for path in paths {
        if remaining == 0 {
            break;
        }

        let mut file = match std::fs::File::open(&path) {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        };

        let size = file.metadata()?.len() as usize;
        let to_read = remaining.min(size);
        let mut data = vec![0u8; to_read];
        file.read_exact(&mut data)?;

        if size > remaining {
            warn!(
                "Project doc `{}` exceeds remaining budget ({} bytes) - truncating.",
                path.display(),
                remaining,
            );
        }

        let text = String::from_utf8_lossy(&data).to_string();
        if !text.trim().is_empty() {
            parts.push(text);
            remaining = remaining.saturating_sub(data.len());
        }
    }

    if parts.is_empty() {
        Ok(None)
    } else {
        Ok(Some(parts.join(PROJECT_DOC_SEPARATOR)))
    }
}

/// Get user instructions by combining config instructions with project docs.
///
/// This is the main entry point for integrating project docs into prompts.
pub async fn get_user_instructions(
    config: &ProjectDocConfig,
    base_instructions: Option<&str>,
) -> Option<String> {
    let project_docs = match read_project_docs(config).await {
        Ok(docs) => docs,
        Err(e) => {
            error!("Error reading project docs: {:#}", e);
            None
        }
    };

    let mut output = String::new();

    // Add base instructions first
    if let Some(instructions) = base_instructions {
        output.push_str(instructions);
    }

    // Add project docs
    if let Some(docs) = project_docs {
        if !output.is_empty() {
            output.push_str("\n\n--- project-doc ---\n\n");
        }
        output.push_str(&docs);
    }

    if output.is_empty() {
        None
    } else {
        Some(output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn make_config(root: &TempDir, max_bytes: usize) -> ProjectDocConfig {
        ProjectDocConfig {
            max_bytes,
            cwd: root.path().to_path_buf(),
            ..Default::default()
        }
    }

    #[test]
    fn test_find_git_root() {
        let tmp = TempDir::new().unwrap();
        
        // No git root initially
        assert!(find_git_root(tmp.path()).is_none());
        
        // Create .git directory
        fs::create_dir(tmp.path().join(".git")).unwrap();
        assert_eq!(
            find_git_root(tmp.path()).unwrap(),
            dunce::canonicalize(tmp.path()).unwrap()
        );
    }

    #[test]
    fn test_discover_empty() {
        let tmp = TempDir::new().unwrap();
        let config = make_config(&tmp, 4096);
        
        let paths = discover_project_doc_paths(&config).unwrap();
        assert!(paths.is_empty());
    }

    #[test]
    fn test_discover_agents_md() {
        let tmp = TempDir::new().unwrap();
        fs::write(tmp.path().join("AGENTS.md"), "hello").unwrap();
        
        let config = make_config(&tmp, 4096);
        let paths = discover_project_doc_paths(&config).unwrap();
        
        assert_eq!(paths.len(), 1);
        assert!(paths[0].ends_with("AGENTS.md"));
    }

    #[test]
    fn test_local_override_preferred() {
        let tmp = TempDir::new().unwrap();
        fs::write(tmp.path().join("AGENTS.md"), "base").unwrap();
        fs::write(tmp.path().join("AGENTS.override.md"), "local").unwrap();
        
        let config = make_config(&tmp, 4096);
        let paths = discover_project_doc_paths(&config).unwrap();
        
        assert_eq!(paths.len(), 1);
        assert!(paths[0].ends_with("AGENTS.override.md"));
    }

    #[tokio::test]
    async fn test_read_project_docs() {
        let tmp = TempDir::new().unwrap();
        fs::write(tmp.path().join("AGENTS.md"), "hello world").unwrap();
        
        let config = make_config(&tmp, 4096);
        let docs = read_project_docs(&config).await.unwrap();
        
        assert_eq!(docs, Some("hello world".to_string()));
    }

    #[tokio::test]
    async fn test_read_truncation() {
        let tmp = TempDir::new().unwrap();
        let content = "A".repeat(2000);
        fs::write(tmp.path().join("AGENTS.md"), &content).unwrap();
        
        let config = make_config(&tmp, 1000);
        let docs = read_project_docs(&config).await.unwrap().unwrap();
        
        assert_eq!(docs.len(), 1000);
    }

    #[tokio::test]
    async fn test_zero_max_bytes() {
        let tmp = TempDir::new().unwrap();
        fs::write(tmp.path().join("AGENTS.md"), "content").unwrap();
        
        let config = make_config(&tmp, 0);
        let docs = read_project_docs(&config).await.unwrap();
        
        assert!(docs.is_none());
    }

    #[test]
    fn test_hierarchical_discovery() {
        let repo = TempDir::new().unwrap();
        
        // Create git marker
        fs::write(repo.path().join(".git"), "gitdir: /path/to/git\n").unwrap();
        
        // Create root AGENTS.md
        fs::write(repo.path().join("AGENTS.md"), "root doc").unwrap();
        
        // Create nested directory with its own AGENTS.md
        let nested = repo.path().join("workspace/crate_a");
        fs::create_dir_all(&nested).unwrap();
        fs::write(nested.join("AGENTS.md"), "crate doc").unwrap();
        
        let config = ProjectDocConfig {
            cwd: nested,
            max_bytes: 4096,
            ..Default::default()
        };
        
        let paths = discover_project_doc_paths(&config).unwrap();
        assert_eq!(paths.len(), 2);
    }

    #[tokio::test]
    async fn test_concatenation() {
        let repo = TempDir::new().unwrap();
        
        // Create git marker
        fs::write(repo.path().join(".git"), "gitdir: /path/to/git\n").unwrap();
        
        // Create root AGENTS.md
        fs::write(repo.path().join("AGENTS.md"), "root").unwrap();
        
        // Create nested directory with its own AGENTS.md
        let nested = repo.path().join("subdir");
        fs::create_dir_all(&nested).unwrap();
        fs::write(nested.join("AGENTS.md"), "nested").unwrap();
        
        let config = ProjectDocConfig {
            cwd: nested,
            max_bytes: 4096,
            ..Default::default()
        };
        
        let docs = read_project_docs(&config).await.unwrap().unwrap();
        assert_eq!(docs, "root\n\nnested");
    }

    #[tokio::test]
    async fn test_get_user_instructions() {
        let tmp = TempDir::new().unwrap();
        fs::write(tmp.path().join("AGENTS.md"), "project rules").unwrap();
        
        let config = make_config(&tmp, 4096);
        
        // With base instructions
        let result = get_user_instructions(&config, Some("base instructions")).await;
        assert!(result.is_some());
        assert!(result.unwrap().contains("base instructions"));
        
        // Without base instructions
        let result = get_user_instructions(&config, None).await;
        assert_eq!(result, Some("project rules".to_string()));
    }
}
