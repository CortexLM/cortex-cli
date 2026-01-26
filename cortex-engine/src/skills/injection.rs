//! Skill injection for progressive disclosure.
//!
//! This module handles loading full skill content only when skills are actually
//! mentioned/used by the user. This implements progressive disclosure: metadata
//! is shown in the system prompt, but full content is loaded on-demand.

use std::io;
use std::path::PathBuf;

use crate::skills::Skill;

/// Collection of injected skill contents.
#[derive(Debug, Default)]
pub struct SkillInjections {
    /// List of injected skills with their full content.
    pub skills: Vec<InjectedSkill>,
    /// Warnings encountered during injection (e.g., failed to read file).
    pub warnings: Vec<String>,
}

impl SkillInjections {
    /// Create a new empty collection.
    pub fn new() -> Self {
        Self::default()
    }

    /// Check if there are any injected skills.
    pub fn is_empty(&self) -> bool {
        self.skills.is_empty()
    }

    /// Get the number of injected skills.
    pub fn len(&self) -> usize {
        self.skills.len()
    }

    /// Check if there are any warnings.
    pub fn has_warnings(&self) -> bool {
        !self.warnings.is_empty()
    }
}

/// A skill that has been loaded with its full content.
#[derive(Debug, Clone)]
pub struct InjectedSkill {
    /// Skill name.
    pub name: String,
    /// Full skill content (from SKILL.md).
    pub content: String,
    /// Path to the skill directory.
    pub path: PathBuf,
}

impl InjectedSkill {
    /// Create a new injected skill.
    pub fn new(
        name: impl Into<String>,
        content: impl Into<String>,
        path: impl Into<PathBuf>,
    ) -> Self {
        Self {
            name: name.into(),
            content: content.into(),
            path: path.into(),
        }
    }

    /// Format the skill for injection into context.
    pub fn format_for_context(&self) -> String {
        format!(
            "# Skill: {}\nPath: {}\n\n{}",
            self.name,
            self.path.display(),
            self.content
        )
    }
}

/// Build skill injections for mentioned skills (loads full content).
///
/// This function loads the full content of skills that have been explicitly
/// mentioned by the user. It implements the "load on demand" part of
/// progressive disclosure.
///
/// # Arguments
/// * `mentioned_skills` - Slice of skills that were mentioned by the user
///
/// # Returns
/// * `io::Result<SkillInjections>` - Collection of loaded skills with their content
pub async fn build_skill_injections(mentioned_skills: &[&Skill]) -> io::Result<SkillInjections> {
    let mut injections = SkillInjections::new();

    for skill in mentioned_skills {
        let skill_md_path = skill.path.join("SKILL.md");

        match tokio::fs::read_to_string(&skill_md_path).await {
            Ok(content) => {
                injections.skills.push(InjectedSkill::new(
                    skill.metadata.name.clone(),
                    content,
                    skill.path.clone(),
                ));
            }
            Err(err) => {
                let warning = format!(
                    "Failed to load skill '{}' from {}: {}",
                    skill.metadata.name,
                    skill_md_path.display(),
                    err
                );
                tracing::warn!("{}", warning);
                injections.warnings.push(warning);
            }
        }
    }

    Ok(injections)
}

/// Build skill injections from skill references (name and path pairs).
///
/// This is a more flexible version that works with skill references
/// rather than full Skill objects.
pub async fn build_skill_injections_from_refs(skill_refs: &[(&str, &PathBuf)]) -> SkillInjections {
    let mut injections = SkillInjections::new();

    for (name, path) in skill_refs {
        let skill_md_path = path.join("SKILL.md");

        match tokio::fs::read_to_string(&skill_md_path).await {
            Ok(content) => {
                injections
                    .skills
                    .push(InjectedSkill::new(*name, content, (*path).clone()));
            }
            Err(err) => {
                let warning = format!(
                    "Failed to load skill '{}' from {}: {}",
                    name,
                    skill_md_path.display(),
                    err
                );
                tracing::warn!("{}", warning);
                injections.warnings.push(warning);
            }
        }
    }

    injections
}

/// Format all injected skills for inclusion in context.
pub fn format_injections_for_context(injections: &SkillInjections) -> Option<String> {
    if injections.is_empty() {
        return None;
    }

    let mut output = String::from("# Active Skills\n\n");
    output.push_str("The following skills have been activated for this request:\n\n");

    for skill in &injections.skills {
        output.push_str(&skill.format_for_context());
        output.push_str("\n---\n\n");
    }

    // Include warnings if any
    if injections.has_warnings() {
        output.push_str("## Skill Loading Warnings\n\n");
        for warning in &injections.warnings {
            output.push_str(&format!("- {}\n", warning));
        }
    }

    Some(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_skill_injections_new() {
        let injections = SkillInjections::new();
        assert!(injections.is_empty());
        assert_eq!(injections.len(), 0);
        assert!(!injections.has_warnings());
    }

    #[test]
    fn test_injected_skill_new() {
        let skill = InjectedSkill::new("test-skill", "# Test Content", "/path/to/skill");
        assert_eq!(skill.name, "test-skill");
        assert_eq!(skill.content, "# Test Content");
    }

    #[test]
    fn test_injected_skill_format_for_context() {
        let skill = InjectedSkill::new(
            "my-skill",
            "Do something",
            PathBuf::from("/skills/my-skill"),
        );
        let formatted = skill.format_for_context();

        assert!(formatted.contains("# Skill: my-skill"));
        assert!(formatted.contains("Do something"));
    }

    #[test]
    fn test_format_injections_for_context_empty() {
        let injections = SkillInjections::new();
        let result = format_injections_for_context(&injections);
        assert!(result.is_none());
    }

    #[test]
    fn test_format_injections_for_context_with_skills() {
        let mut injections = SkillInjections::new();
        injections.skills.push(InjectedSkill::new(
            "skill-a",
            "Content A",
            PathBuf::from("/path/a"),
        ));
        injections.skills.push(InjectedSkill::new(
            "skill-b",
            "Content B",
            PathBuf::from("/path/b"),
        ));

        let result = format_injections_for_context(&injections).unwrap();
        assert!(result.contains("# Active Skills"));
        assert!(result.contains("skill-a"));
        assert!(result.contains("skill-b"));
        assert!(result.contains("Content A"));
        assert!(result.contains("Content B"));
    }

    #[test]
    fn test_format_injections_with_warnings() {
        let mut injections = SkillInjections::new();
        injections.skills.push(InjectedSkill::new(
            "skill-a",
            "Content A",
            PathBuf::from("/path/a"),
        ));
        injections
            .warnings
            .push("Failed to load skill-b".to_string());

        let result = format_injections_for_context(&injections).unwrap();
        assert!(result.contains("## Skill Loading Warnings"));
        assert!(result.contains("Failed to load skill-b"));
    }
}
