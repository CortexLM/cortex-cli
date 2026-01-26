//! Skill rendering for system prompt (metadata only - progressive disclosure).
//!
//! This module provides functionality to render the skills section for the system prompt.
//! It only includes metadata (name, description, path) to keep the initial context small.
//! Full skill content is loaded on-demand when the skill is actually mentioned/used.

use std::path::Path;

use crate::skills::Skill;

/// Render skills section for system prompt (metadata only).
///
/// This implements progressive disclosure: only skill metadata is included
/// in the system prompt. Full skill content is loaded later via `build_skill_injections`
/// when the skill is explicitly mentioned by the user.
///
/// # Arguments
/// * `skills` - Slice of skills to render
///
/// # Returns
/// * `Some(String)` - Formatted skills section if skills are available
/// * `None` - If no skills are provided
pub fn render_skills_section(skills: &[Skill]) -> Option<String> {
    if skills.is_empty() {
        return None;
    }

    let mut output = String::from("# Available Skills\n\n");
    output.push_str("You can use these skills by mentioning them with $ prefix.\n\n");

    for skill in skills {
        output.push_str(&format!("## ${}\n", skill.metadata.name));
        output.push_str(&format!("{}\n", skill.metadata.description));
        output.push_str(&format!("Path: {}\n\n", normalize_path(&skill.path)));
    }

    Some(output)
}

/// Render a detailed skills section with usage instructions.
///
/// This is a more comprehensive version that includes guidelines on how to use skills.
pub fn render_skills_section_detailed(skills: &[Skill]) -> Option<String> {
    if skills.is_empty() {
        return None;
    }

    let mut lines: Vec<String> = Vec::new();
    lines.push("## Skills".to_string());
    lines.push(
        "A skill is a set of local instructions to follow that is stored in a `SKILL.md` file. \
         Below is the list of skills that can be used. Each entry includes a name, description, \
         and file path so you can open the source for full instructions when using a specific skill."
            .to_string(),
    );
    lines.push("### Available skills".to_string());

    for skill in skills {
        let path_str = normalize_path(&skill.path);
        let name = &skill.metadata.name;
        let description = &skill.metadata.description;
        lines.push(format!("- {name}: {description} (file: {path_str})"));
    }

    lines.push("### How to use skills".to_string());
    lines.push(
        r###"- Discovery: The list above is the skills available in this session (name + description + file path). Skill bodies live on disk at the listed paths.
- Trigger rules: If the user names a skill (with `$SkillName` or plain text) OR the task clearly matches a skill's description shown above, you must use that skill for that turn. Multiple mentions mean use them all. Do not carry skills across turns unless re-mentioned.
- Missing/blocked: If a named skill isn't in the list or the path can't be read, say so briefly and continue with the best fallback.
- How to use a skill (progressive disclosure):
  1) After deciding to use a skill, open its `SKILL.md`. Read only enough to follow the workflow.
  2) If `SKILL.md` points to extra folders such as `references/`, load only the specific files needed for the request; don't bulk-load everything.
  3) If `scripts/` exist, prefer running or patching them instead of retyping large code blocks.
  4) If `assets/` or templates exist, reuse them instead of recreating from scratch.
- Coordination and sequencing:
  - If multiple skills apply, choose the minimal set that covers the request and state the order you'll use them.
  - Announce which skill(s) you're using and why (one short line). If you skip an obvious skill, say why.
- Context hygiene:
  - Keep context small: summarize long sections instead of pasting them; only load extra files when needed.
  - Avoid deep reference-chasing: prefer opening only files directly linked from `SKILL.md` unless you're blocked.
  - When variants exist (frameworks, providers, domains), pick only the relevant reference file(s) and note that choice.
- Safety and fallback: If a skill can't be applied cleanly (missing files, unclear instructions), state the issue, pick the next-best approach, and continue."###
            .to_string(),
    );

    Some(lines.join("\n"))
}

/// Normalize path for display (convert backslashes to forward slashes).
fn normalize_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::skills::{SkillBuilder, SkillScope};

    fn create_test_skill(name: &str, description: &str, path: &str) -> Skill {
        SkillBuilder::new(name)
            .description(description)
            .path(PathBuf::from(path))
            .scope(SkillScope::User)
            .build()
            .unwrap()
    }

    #[test]
    fn test_render_skills_section_empty() {
        let result = render_skills_section(&[]);
        assert!(result.is_none());
    }

    #[test]
    fn test_render_skills_section_single() {
        let skills = vec![create_test_skill(
            "test-skill",
            "A test skill",
            "/path/to/skill",
        )];

        let result = render_skills_section(&skills).unwrap();
        assert!(result.contains("# Available Skills"));
        assert!(result.contains("$test-skill"));
        assert!(result.contains("A test skill"));
        assert!(result.contains("/path/to/skill"));
    }

    #[test]
    fn test_render_skills_section_multiple() {
        let skills = vec![
            create_test_skill("skill-a", "First skill", "/path/a"),
            create_test_skill("skill-b", "Second skill", "/path/b"),
        ];

        let result = render_skills_section(&skills).unwrap();
        assert!(result.contains("$skill-a"));
        assert!(result.contains("$skill-b"));
    }

    #[test]
    fn test_render_skills_section_detailed() {
        let skills = vec![create_test_skill(
            "test-skill",
            "A test skill",
            "/path/to/skill",
        )];

        let result = render_skills_section_detailed(&skills).unwrap();
        assert!(result.contains("## Skills"));
        assert!(result.contains("### Available skills"));
        assert!(result.contains("### How to use skills"));
        assert!(result.contains("progressive disclosure"));
    }

    #[test]
    fn test_normalize_path_windows() {
        let path = PathBuf::from(r"C:\Users\test\skill");
        let normalized = normalize_path(&path);
        assert!(!normalized.contains('\\'));
        assert!(normalized.contains('/'));
    }
}
