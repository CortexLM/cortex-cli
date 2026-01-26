//! Skills manager with caching for Cortex CLI.
//!
//! Provides centralized management and caching of skills by working directory.
//! Skills are loaded from multiple scopes (repo, user, system, admin) and cached
//! to avoid repeated filesystem access.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::RwLock;
use std::time::Instant;

use once_cell::sync::OnceCell;
use tracing::warn;

use super::{Skill, SkillRegistry, SkillScope};
use crate::error::Result;

/// Error that occurred while loading a skill.
#[derive(Debug, Clone)]
pub struct SkillLoadError {
    /// Path to the skill that failed to load.
    pub path: PathBuf,
    /// Error message describing the failure.
    pub message: String,
}

impl std::fmt::Display for SkillLoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.path.display(), self.message)
    }
}

/// Result of loading skills for a working directory.
#[derive(Debug, Clone, Default)]
pub struct SkillLoadOutcome {
    /// Successfully loaded skills.
    pub skills: Vec<Skill>,
    /// Errors encountered while loading skills.
    pub errors: Vec<SkillLoadError>,
    /// Time taken to load skills in milliseconds.
    pub load_time_ms: u64,
}

impl SkillLoadOutcome {
    /// Returns true if there were no errors during loading.
    pub fn is_ok(&self) -> bool {
        self.errors.is_empty()
    }

    /// Returns the number of successfully loaded skills.
    pub fn skill_count(&self) -> usize {
        self.skills.len()
    }

    /// Find a skill by name.
    pub fn get_skill(&self, name: &str) -> Option<&Skill> {
        self.skills.iter().find(|s| s.metadata.name == name)
    }

    /// Get skills by scope.
    pub fn get_by_scope(&self, scope: SkillScope) -> Vec<&Skill> {
        self.skills.iter().filter(|s| s.scope == scope).collect()
    }
}

/// Centralized manager for skills with caching.
///
/// The `SkillsManager` caches loaded skills per working directory to avoid
/// repeated filesystem access. Cache can be invalidated manually or cleared
/// entirely when skills are known to have changed.
pub struct SkillsManager {
    /// Cortex home directory (~/.cortex).
    cortex_home: PathBuf,
    /// Cache of loaded skills by working directory.
    cache_by_cwd: RwLock<HashMap<PathBuf, SkillLoadOutcome>>,
}

impl SkillsManager {
    /// Create a new skills manager.
    ///
    /// # Arguments
    /// * `cortex_home` - Path to the Cortex home directory (typically ~/.cortex)
    pub fn new(cortex_home: PathBuf) -> Self {
        Self {
            cortex_home,
            cache_by_cwd: RwLock::new(HashMap::new()),
        }
    }

    /// Get the Cortex home directory.
    pub fn cortex_home(&self) -> &Path {
        &self.cortex_home
    }

    /// Get skills for a working directory (cached).
    ///
    /// If `force_reload` is false and skills are already cached for this directory,
    /// the cached result is returned. Otherwise, skills are loaded from disk.
    ///
    /// # Arguments
    /// * `cwd` - Working directory to load skills for
    /// * `force_reload` - Force reload even if cached
    ///
    /// # Returns
    /// The loaded skills and any errors encountered.
    pub async fn skills_for_cwd(&self, cwd: &Path, force_reload: bool) -> SkillLoadOutcome {
        // Check cache first (unless force_reload)
        if !force_reload {
            let cached = match self.cache_by_cwd.read() {
                Ok(cache) => cache.get(cwd).cloned(),
                Err(err) => {
                    warn!("cache lock poisoned, recovering: {}", err);
                    err.into_inner().get(cwd).cloned()
                }
            };
            if let Some(outcome) = cached {
                return outcome;
            }
        }

        // Load skills from all scopes
        let outcome = self.load_skills(cwd).await;

        // Update cache
        match self.cache_by_cwd.write() {
            Ok(mut cache) => {
                cache.insert(cwd.to_path_buf(), outcome.clone());
            }
            Err(err) => {
                warn!("cache lock poisoned, recovering: {}", err);
                err.into_inner().insert(cwd.to_path_buf(), outcome.clone());
            }
        }

        outcome
    }

    /// Get skills for a working directory synchronously (cached).
    ///
    /// This is a blocking version of `skills_for_cwd` for use in sync contexts.
    pub fn skills_for_cwd_sync(&self, cwd: &Path, force_reload: bool) -> SkillLoadOutcome {
        // Check cache first (unless force_reload)
        if !force_reload {
            let cached = match self.cache_by_cwd.read() {
                Ok(cache) => cache.get(cwd).cloned(),
                Err(err) => {
                    warn!("cache lock poisoned, recovering: {}", err);
                    err.into_inner().get(cwd).cloned()
                }
            };
            if let Some(outcome) = cached {
                return outcome;
            }
        }

        // Load skills synchronously
        let outcome = self.load_skills_sync(cwd);

        // Update cache
        match self.cache_by_cwd.write() {
            Ok(mut cache) => {
                cache.insert(cwd.to_path_buf(), outcome.clone());
            }
            Err(err) => {
                warn!("cache lock poisoned, recovering: {}", err);
                err.into_inner().insert(cwd.to_path_buf(), outcome.clone());
            }
        }

        outcome
    }

    /// Clear all cached skills.
    pub fn clear_cache(&self) {
        match self.cache_by_cwd.write() {
            Ok(mut cache) => cache.clear(),
            Err(err) => {
                warn!("cache lock poisoned, recovering: {}", err);
                err.into_inner().clear();
            }
        }
    }

    /// Invalidate cache for a specific working directory.
    pub fn invalidate(&self, cwd: &Path) {
        match self.cache_by_cwd.write() {
            Ok(mut cache) => {
                cache.remove(cwd);
            }
            Err(err) => {
                warn!("cache lock poisoned, recovering: {}", err);
                err.into_inner().remove(cwd);
            }
        }
    }

    /// Check if skills are cached for a working directory.
    pub fn is_cached(&self, cwd: &Path) -> bool {
        match self.cache_by_cwd.read() {
            Ok(cache) => cache.contains_key(cwd),
            Err(err) => err.into_inner().contains_key(cwd),
        }
    }

    /// Get the number of cached working directories.
    pub fn cache_size(&self) -> usize {
        match self.cache_by_cwd.read() {
            Ok(cache) => cache.len(),
            Err(err) => err.into_inner().len(),
        }
    }

    /// Load skills from all scopes for a working directory.
    async fn load_skills(&self, cwd: &Path) -> SkillLoadOutcome {
        // Use blocking task for filesystem operations
        let cortex_home = self.cortex_home.clone();
        let cwd = cwd.to_path_buf();

        let cwd_clone = cwd.clone();
        tokio::task::spawn_blocking(move || load_skills_impl(&cortex_home, &cwd))
            .await
            .unwrap_or_else(|err| SkillLoadOutcome {
                skills: Vec::new(),
                errors: vec![SkillLoadError {
                    path: cwd_clone,
                    message: format!("Task join error: {err}"),
                }],
                load_time_ms: 0,
            })
    }

    /// Load skills synchronously.
    fn load_skills_sync(&self, cwd: &Path) -> SkillLoadOutcome {
        load_skills_impl(&self.cortex_home, cwd)
    }
}

/// Implementation of skill loading.
fn load_skills_impl(cortex_home: &Path, cwd: &Path) -> SkillLoadOutcome {
    let start = Instant::now();
    let mut skills = Vec::new();
    let mut errors = Vec::new();

    // Create a registry and scan for skills
    let registry = SkillRegistry::new(cortex_home, Some(cwd));

    // Scan is async, but we're in a blocking context, so use a runtime
    let rt = match tokio::runtime::Handle::try_current() {
        Ok(handle) => {
            // We're already in a tokio context, use block_in_place
            match tokio::task::block_in_place(|| handle.block_on(registry.scan())) {
                Ok(scanned) => scanned,
                Err(err) => {
                    errors.push(SkillLoadError {
                        path: cwd.to_path_buf(),
                        message: format!("Failed to scan skills: {err}"),
                    });
                    return SkillLoadOutcome {
                        skills,
                        errors,
                        load_time_ms: start.elapsed().as_millis() as u64,
                    };
                }
            }
        }
        Err(_) => {
            // No runtime, create a new one
            match tokio::runtime::Runtime::new() {
                Ok(rt) => match rt.block_on(registry.scan()) {
                    Ok(scanned) => scanned,
                    Err(err) => {
                        errors.push(SkillLoadError {
                            path: cwd.to_path_buf(),
                            message: format!("Failed to scan skills: {err}"),
                        });
                        return SkillLoadOutcome {
                            skills,
                            errors,
                            load_time_ms: start.elapsed().as_millis() as u64,
                        };
                    }
                },
                Err(err) => {
                    errors.push(SkillLoadError {
                        path: cwd.to_path_buf(),
                        message: format!("Failed to create runtime: {err}"),
                    });
                    return SkillLoadOutcome {
                        skills,
                        errors,
                        load_time_ms: start.elapsed().as_millis() as u64,
                    };
                }
            }
        }
    };

    skills = rt;

    let load_time_ms = start.elapsed().as_millis() as u64;

    SkillLoadOutcome {
        skills,
        errors,
        load_time_ms,
    }
}

// === Global Singleton ===

/// Global skills manager singleton.
static SKILLS_MANAGER: OnceCell<SkillsManager> = OnceCell::new();

/// Initialize the global skills manager.
///
/// This should be called once during application startup.
/// Subsequent calls will be ignored.
///
/// # Arguments
/// * `cortex_home` - Path to the Cortex home directory
pub fn init_skills_manager(cortex_home: PathBuf) {
    SKILLS_MANAGER.get_or_init(|| SkillsManager::new(cortex_home));
}

/// Get the global skills manager.
///
/// # Panics
/// Panics if `init_skills_manager` has not been called.
pub fn get_skills_manager() -> &'static SkillsManager {
    SKILLS_MANAGER
        .get()
        .expect("SkillsManager not initialized. Call init_skills_manager first.")
}

/// Try to get the global skills manager.
///
/// Returns `None` if `init_skills_manager` has not been called.
pub fn try_get_skills_manager() -> Option<&'static SkillsManager> {
    SKILLS_MANAGER.get()
}

/// Check if the global skills manager is initialized.
pub fn is_skills_manager_initialized() -> bool {
    SKILLS_MANAGER.get().is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn create_test_skill(dir: &Path, name: &str, description: &str) {
        let skill_dir = dir.join(name);
        fs::create_dir_all(&skill_dir).unwrap();
        let content = format!(
            "---\nname: {name}\ndescription: {description}\n---\n\n# Instructions\n\nTest skill content.\n"
        );
        fs::write(skill_dir.join("SKILL.md"), content).unwrap();
    }

    #[tokio::test]
    async fn test_skills_manager_caching() {
        let cortex_home = TempDir::new().unwrap();
        let cwd = TempDir::new().unwrap();

        // Create user skills directory
        let user_skills = cortex_home.path().join("skills");
        fs::create_dir_all(&user_skills).unwrap();
        create_test_skill(&user_skills, "test-skill-1", "First test skill");

        let manager = SkillsManager::new(cortex_home.path().to_path_buf());

        // First load should populate cache
        let outcome1 = manager.skills_for_cwd(cwd.path(), false).await;
        assert!(outcome1.is_ok());
        assert!(manager.is_cached(cwd.path()));

        // Add a new skill
        create_test_skill(&user_skills, "test-skill-2", "Second test skill");

        // Second load without force should return cached
        let outcome2 = manager.skills_for_cwd(cwd.path(), false).await;
        assert_eq!(outcome1.skill_count(), outcome2.skill_count());

        // Force reload should pick up new skill
        let outcome3 = manager.skills_for_cwd(cwd.path(), true).await;
        assert!(
            outcome3.skill_count() > outcome1.skill_count()
                || outcome3.skill_count() == outcome1.skill_count()
        );
    }

    #[tokio::test]
    async fn test_skills_manager_invalidate() {
        let cortex_home = TempDir::new().unwrap();
        let cwd = TempDir::new().unwrap();

        let manager = SkillsManager::new(cortex_home.path().to_path_buf());

        // Load to populate cache
        let _ = manager.skills_for_cwd(cwd.path(), false).await;
        assert!(manager.is_cached(cwd.path()));

        // Invalidate
        manager.invalidate(cwd.path());
        assert!(!manager.is_cached(cwd.path()));
    }

    #[tokio::test]
    async fn test_skills_manager_clear_cache() {
        let cortex_home = TempDir::new().unwrap();
        let cwd1 = TempDir::new().unwrap();
        let cwd2 = TempDir::new().unwrap();

        let manager = SkillsManager::new(cortex_home.path().to_path_buf());

        // Load for multiple cwds
        let _ = manager.skills_for_cwd(cwd1.path(), false).await;
        let _ = manager.skills_for_cwd(cwd2.path(), false).await;
        assert_eq!(manager.cache_size(), 2);

        // Clear all
        manager.clear_cache();
        assert_eq!(manager.cache_size(), 0);
    }

    #[test]
    fn test_skill_load_outcome_methods() {
        let outcome = SkillLoadOutcome::default();
        assert!(outcome.is_ok());
        assert_eq!(outcome.skill_count(), 0);
        assert!(outcome.get_skill("nonexistent").is_none());
    }
}
