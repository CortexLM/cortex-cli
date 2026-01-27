//! Droid loader for reading droids from filesystem.

use std::path::{Path, PathBuf};

use tracing::{debug, warn};

use super::config::{DroidConfig, DroidError};

/// Loader for droids from filesystem.
#[derive(Debug, Clone)]
pub struct DroidLoader {
    /// Search paths in order of priority.
    search_paths: Vec<PathBuf>,
}

impl Default for DroidLoader {
    fn default() -> Self {
        Self::new()
    }
}

impl DroidLoader {
    /// Create a new loader with no paths.
    pub fn new() -> Self {
        Self {
            search_paths: Vec::new(),
        }
    }

    /// Create a loader with default paths.
    ///
    /// Default paths:
    /// 1. `.cortex/droids/` (project-local)
    /// 2. `~/.config/cortex/droids/` (global)
    pub fn with_default_paths(project_root: Option<&Path>) -> Self {
        let mut loader = Self::new();

        // Project-local droids
        if let Some(root) = project_root {
            loader.search_paths.push(root.join(".cortex/droids"));
        }

        // Global droids
        if let Some(config) = dirs::config_dir() {
            loader.search_paths.push(config.join("cortex/droids"));
        }

        loader
    }

    /// Add a search path.
    pub fn add_path(&mut self, path: impl Into<PathBuf>) {
        let path = path.into();
        if !self.search_paths.contains(&path) {
            self.search_paths.push(path);
        }
    }

    /// Prepend a search path (highest priority).
    pub fn prepend_path(&mut self, path: impl Into<PathBuf>) {
        let path = path.into();
        if !self.search_paths.contains(&path) {
            self.search_paths.insert(0, path);
        }
    }

    /// Get the search paths.
    pub fn search_paths(&self) -> &[PathBuf] {
        &self.search_paths
    }

    /// Load all droids from all search paths.
    pub async fn load_all(&self) -> Result<Vec<DroidConfig>, DroidError> {
        let mut droids = Vec::new();
        let mut seen_names = std::collections::HashSet::new();

        for path in &self.search_paths {
            if !path.exists() {
                debug!("Droid directory {:?} does not exist, skipping", path);
                continue;
            }

            match self.load_from_dir(path).await {
                Ok(dir_droids) => {
                    for droid in dir_droids {
                        if !seen_names.contains(&droid.name) {
                            seen_names.insert(droid.name.clone());
                            droids.push(droid);
                        } else {
                            debug!("Skipping duplicate droid '{}' from {:?}", droid.name, path);
                        }
                    }
                }
                Err(e) => {
                    warn!("Error loading droids from {:?}: {}", path, e);
                }
            }
        }

        Ok(droids)
    }

    /// Load droids from a specific directory.
    async fn load_from_dir(&self, dir: &Path) -> Result<Vec<DroidConfig>, DroidError> {
        let mut droids = Vec::new();

        let mut entries = tokio::fs::read_dir(dir).await?;

        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();

            // Only process .md files
            if path.extension().is_some_and(|e| e == "md") {
                match self.load_droid(&path).await {
                    Ok(droid) => {
                        debug!("Loaded droid '{}' from {:?}", droid.name, path);
                        droids.push(droid);
                    }
                    Err(e) => {
                        warn!("Failed to load droid from {:?}: {}", path, e);
                    }
                }
            }
        }

        Ok(droids)
    }

    /// Load a single droid from a file.
    async fn load_droid(&self, path: &Path) -> Result<DroidConfig, DroidError> {
        let content = tokio::fs::read_to_string(path).await?;

        // Parse frontmatter YAML
        let (frontmatter, body) = parse_frontmatter(&content)?;

        let mut config: DroidConfig = serde_yaml::from_value(frontmatter)?;
        config.prompt = body;

        // Use filename if name not set
        if config.name.is_empty() {
            config.name = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("unnamed")
                .to_string();
        }

        Ok(config)
    }

    /// Check if a droid exists by name.
    pub async fn exists(&self, name: &str) -> bool {
        for dir in &self.search_paths {
            let path = dir.join(format!("{}.md", name));
            if tokio::fs::try_exists(&path).await.unwrap_or(false) {
                return true;
            }
        }
        false
    }

    /// Get the path where a droid would be saved.
    pub fn droid_path(&self, name: &str) -> Option<PathBuf> {
        self.search_paths
            .first()
            .map(|dir| dir.join(format!("{}.md", name)))
    }
}

/// Parse YAML frontmatter from content.
fn parse_frontmatter(content: &str) -> Result<(serde_yaml::Value, String), DroidError> {
    let content = content.trim();

    if !content.starts_with("---") {
        return Ok((
            serde_yaml::Value::Mapping(serde_yaml::Mapping::new()),
            content.to_string(),
        ));
    }

    let end = content[3..]
        .find("\n---")
        .ok_or_else(|| DroidError::InvalidFrontmatter("Missing closing '---'".to_string()))?;

    let yaml_str = &content[3..end + 3];
    let body = content[end + 7..].trim();

    let frontmatter: serde_yaml::Value = serde_yaml::from_str(yaml_str)?;

    Ok((frontmatter, body.to_string()))
}

/// Synchronous version of the loader.
pub mod sync {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::DroidError;
    use crate::droid::DroidConfig;

    /// Load droids from a directory synchronously.
    pub fn load_from_dir(dir: &Path) -> Result<Vec<DroidConfig>, DroidError> {
        let mut droids = Vec::new();

        if !dir.exists() {
            return Ok(droids);
        }

        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();

            if path.extension().is_some_and(|e| e == "md") {
                match load_from_file(&path) {
                    Ok(droid) => droids.push(droid),
                    Err(e) => {
                        tracing::warn!("Failed to load droid from {:?}: {}", path, e);
                    }
                }
            }
        }

        Ok(droids)
    }

    /// Load a droid from a file synchronously.
    pub fn load_from_file(path: &Path) -> Result<DroidConfig, DroidError> {
        let content = fs::read_to_string(path)?;

        let (frontmatter, body) = super::parse_frontmatter(&content)?;

        let mut config: DroidConfig = serde_yaml::from_value(frontmatter)?;
        config.prompt = body;

        if config.name.is_empty() {
            config.name = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("unnamed")
                .to_string();
        }

        Ok(config)
    }

    /// Get default search directories.
    pub fn default_search_dirs(project_root: Option<&Path>) -> Vec<PathBuf> {
        let mut dirs = Vec::new();

        if let Some(root) = project_root {
            dirs.push(root.join(".cortex/droids"));
        }

        if let Some(config) = dirs::config_dir() {
            dirs.push(config.join("cortex/droids"));
        }

        dirs
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_parse_frontmatter() {
        let content = r#"---
name: test-droid
description: A test droid
---

This is the prompt."#;

        let (fm, body) = parse_frontmatter(content).unwrap();

        assert_eq!(fm["name"].as_str(), Some("test-droid"));
        assert_eq!(fm["description"].as_str(), Some("A test droid"));
        assert_eq!(body, "This is the prompt.");
    }

    #[test]
    fn test_parse_frontmatter_no_yaml() {
        let content = "Just a prompt without frontmatter.";
        let (fm, body) = parse_frontmatter(content).unwrap();

        assert!(fm.as_mapping().unwrap().is_empty());
        assert_eq!(body, content);
    }

    #[test]
    fn test_parse_frontmatter_missing_closing() {
        let content = r#"---
name: test
No closing delimiter"#;

        let result = parse_frontmatter(content);
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_loader_with_default_paths() {
        let temp = TempDir::new().unwrap();
        let loader = DroidLoader::with_default_paths(Some(temp.path()));

        let paths = loader.search_paths();
        assert!(!paths.is_empty());
        assert!(paths[0].ends_with(".cortex/droids"));
    }

    #[tokio::test]
    async fn test_load_droid() {
        let temp = TempDir::new().unwrap();

        std::fs::write(
            temp.path().join("test-droid.md"),
            r#"---
name: test-droid
description: A test droid
model: gpt-4
reasoning_effort: high
tools: read-only
---

You are a helpful test droid."#,
        )
        .unwrap();

        let mut loader = DroidLoader::new();
        loader.add_path(temp.path().to_path_buf());

        let droids = loader.load_all().await.unwrap();

        assert_eq!(droids.len(), 1);
        let droid = &droids[0];
        assert_eq!(droid.name, "test-droid");
        assert_eq!(droid.description, "A test droid");
        assert_eq!(droid.model, "gpt-4");
        assert_eq!(droid.prompt, "You are a helpful test droid.");
    }

    #[tokio::test]
    async fn test_load_droid_name_from_filename() {
        let temp = TempDir::new().unwrap();

        // No name in frontmatter
        std::fs::write(
            temp.path().join("my-droid.md"),
            r#"---
description: A droid
---

Prompt content."#,
        )
        .unwrap();

        let mut loader = DroidLoader::new();
        loader.add_path(temp.path().to_path_buf());

        let droids = loader.load_all().await.unwrap();

        assert_eq!(droids.len(), 1);
        assert_eq!(droids[0].name, "my-droid");
    }

    #[tokio::test]
    async fn test_droid_precedence() {
        let temp1 = TempDir::new().unwrap();
        let temp2 = TempDir::new().unwrap();

        // Same name in both directories
        std::fs::write(
            temp1.path().join("dupe.md"),
            "---\nname: dupe\ndescription: First\n---\nFirst",
        )
        .unwrap();

        std::fs::write(
            temp2.path().join("dupe.md"),
            "---\nname: dupe\ndescription: Second\n---\nSecond",
        )
        .unwrap();

        let mut loader = DroidLoader::new();
        loader.add_path(temp1.path().to_path_buf());
        loader.add_path(temp2.path().to_path_buf());

        let droids = loader.load_all().await.unwrap();

        assert_eq!(droids.len(), 1);
        assert_eq!(droids[0].description, "First"); // First takes precedence
    }

    #[test]
    fn test_sync_load() {
        let temp = TempDir::new().unwrap();

        std::fs::write(
            temp.path().join("sync-droid.md"),
            "---\nname: sync-droid\n---\nSync prompt",
        )
        .unwrap();

        let droids = sync::load_from_dir(temp.path()).unwrap();

        assert_eq!(droids.len(), 1);
        assert_eq!(droids[0].name, "sync-droid");
    }
}
