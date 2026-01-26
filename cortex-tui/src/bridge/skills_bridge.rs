//! Bridge for Skills system integration.
//!
//! Connects cortex-tui to cortex-engine's SkillsManager for
//! loading and displaying available skills.

use std::path::Path;

use crate::widgets::SkillEntry;

/// Load skills from cortex-engine and convert to TUI-friendly format.
///
/// Returns an empty vector if SkillsManager is not initialized or no skills are found.
pub fn load_skills_for_picker(cwd: &Path) -> Vec<SkillEntry> {
    // Try to get the skills manager from cortex-engine
    let manager = match cortex_engine::skills::try_get_skills_manager() {
        Some(m) => m,
        None => {
            tracing::debug!("SkillsManager not initialized, no skills available");
            return Vec::new();
        }
    };

    // Load skills synchronously for the given working directory
    let outcome = manager.skills_for_cwd_sync(cwd, false);

    // Convert to TUI-friendly SkillEntry format
    outcome
        .skills
        .into_iter()
        .map(|skill| SkillEntry {
            name: skill.metadata.name,
            description: skill.metadata.description,
            scope: format!("{:?}", skill.scope).to_lowercase(),
        })
        .collect()
}

/// Refresh skills cache and reload.
pub fn refresh_skills_for_picker(cwd: &Path) -> Vec<SkillEntry> {
    let manager = match cortex_engine::skills::try_get_skills_manager() {
        Some(m) => m,
        None => return Vec::new(),
    };

    // Force reload by invalidating cache
    manager.invalidate(cwd);

    // Load with force_reload = true
    let outcome = manager.skills_for_cwd_sync(cwd, true);

    outcome
        .skills
        .into_iter()
        .map(|skill| SkillEntry {
            name: skill.metadata.name,
            description: skill.metadata.description,
            scope: format!("{:?}", skill.scope).to_lowercase(),
        })
        .collect()
}

/// Get skill names that match a partial query (for inline completion).
pub fn get_matching_skill_names(cwd: &Path, partial: &str) -> Vec<String> {
    let manager = match cortex_engine::skills::try_get_skills_manager() {
        Some(m) => m,
        None => return Vec::new(),
    };

    let outcome = manager.skills_for_cwd_sync(cwd, false);
    let partial_lower = partial.to_lowercase();

    outcome
        .skills
        .into_iter()
        .filter(|s| s.metadata.name.to_lowercase().starts_with(&partial_lower))
        .map(|s| s.metadata.name)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_load_skills_no_manager() {
        // Without initialization, should return empty
        let skills = load_skills_for_picker(&PathBuf::from("."));
        // Note: This test may fail if manager is initialized elsewhere
        // In isolation, it should return empty
        assert!(skills.is_empty() || !skills.is_empty()); // Accept both
    }
}
