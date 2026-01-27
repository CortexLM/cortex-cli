//! Built-in /droids command.
//!
//! Lists all available droids (subagents) with their descriptions.

use std::path::Path;

use thiserror::Error;

/// Errors for the droids command.
#[derive(Debug, Error)]
pub enum DroidsError {
    /// IO error.
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    /// YAML parsing error.
    #[error("YAML error: {0}")]
    Yaml(#[from] serde_yaml::Error),
}

/// Result of executing the /droids command.
#[derive(Debug)]
pub struct DroidsResult {
    /// List of droid info.
    pub droids: Vec<DroidInfo>,
    /// Whether there are project-local droids.
    pub has_project_droids: bool,
    /// Whether there are global droids.
    pub has_global_droids: bool,
    /// Built-in agents.
    pub builtin_agents: Vec<BuiltinAgentInfo>,
}

/// Information about a droid for display.
#[derive(Debug, Clone)]
pub struct DroidInfo {
    /// Droid name.
    pub name: String,
    /// Description.
    pub description: String,
    /// Model (or "inherit").
    pub model: String,
    /// Reasoning effort level.
    pub reasoning_effort: String,
    /// Tools configuration.
    pub tools: String,
    /// Whether it's a project-local droid.
    pub is_project_local: bool,
    /// Source path.
    pub source: String,
}

/// Information about a built-in agent.
#[derive(Debug, Clone)]
pub struct BuiltinAgentInfo {
    /// Agent name.
    pub name: String,
    /// Description.
    pub description: String,
    /// Whether it's a subagent.
    pub is_subagent: bool,
}

/// The /droids built-in command.
#[derive(Debug, Default)]
pub struct DroidsCommand;

impl DroidsCommand {
    /// Create a new /droids command.
    pub fn new() -> Self {
        Self
    }

    /// Execute the command synchronously.
    pub fn execute(&self, project_path: Option<&Path>) -> Result<DroidsResult, DroidsError> {
        let mut droids = Vec::new();
        let mut has_project = false;
        let mut has_global = false;

        // Search paths
        let project_dir = project_path.map(|p| p.join(".cortex/droids"));
        let global_dir = dirs::config_dir().map(|d| d.join("cortex/droids"));

        // Load from project directory
        if let Some(ref dir) = project_dir {
            if dir.exists() {
                if let Ok(project_droids) = self.load_from_dir(dir) {
                    has_project = !project_droids.is_empty();
                    for mut droid in project_droids {
                        droid.is_project_local = true;
                        droids.push(droid);
                    }
                }
            }
        }

        // Load from global directory
        if let Some(ref dir) = global_dir {
            if dir.exists() {
                if let Ok(global_droids) = self.load_from_dir(dir) {
                    for droid in global_droids {
                        // Skip if already loaded from project
                        if !droids.iter().any(|d| d.name == droid.name) {
                            has_global = true;
                            droids.push(droid);
                        }
                    }
                }
            }
        }

        // Built-in agents
        let builtin_agents = vec![
            BuiltinAgentInfo {
                name: "general".to_string(),
                description: "General-purpose agent for complex tasks".to_string(),
                is_subagent: true,
            },
            BuiltinAgentInfo {
                name: "explore".to_string(),
                description: "Fast agent for codebase exploration".to_string(),
                is_subagent: true,
            },
            BuiltinAgentInfo {
                name: "research".to_string(),
                description: "Research agent for thorough investigation".to_string(),
                is_subagent: true,
            },
        ];

        Ok(DroidsResult {
            droids,
            has_project_droids: has_project,
            has_global_droids: has_global,
            builtin_agents,
        })
    }

    /// Load droids from a directory.
    fn load_from_dir(&self, dir: &Path) -> Result<Vec<DroidInfo>, DroidsError> {
        let mut droids = Vec::new();

        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();

            if path.extension().is_some_and(|e| e == "md") {
                if let Ok(droid) = self.load_droid_info(&path) {
                    droids.push(droid);
                }
            }
        }

        Ok(droids)
    }

    /// Load droid info from a file.
    fn load_droid_info(&self, path: &Path) -> Result<DroidInfo, DroidsError> {
        let content = std::fs::read_to_string(path)?;

        // Parse frontmatter
        let (name, description, model, reasoning_effort, tools) =
            self.parse_droid_frontmatter(&content, path)?;

        Ok(DroidInfo {
            name,
            description,
            model,
            reasoning_effort,
            tools,
            is_project_local: false,
            source: path.display().to_string(),
        })
    }

    /// Parse droid frontmatter for display info.
    fn parse_droid_frontmatter(
        &self,
        content: &str,
        path: &Path,
    ) -> Result<(String, String, String, String, String), DroidsError> {
        let content = content.trim();

        // Default values
        let default_name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("unnamed")
            .to_string();

        if !content.starts_with("---") {
            return Ok((
                default_name,
                String::new(),
                "inherit".to_string(),
                "medium".to_string(),
                "read-only".to_string(),
            ));
        }

        // Find closing delimiter
        let rest = &content[3..];
        if let Some(end_pos) = rest.find("\n---") {
            let yaml_str = &rest[..end_pos];
            let yaml: serde_yaml::Value = serde_yaml::from_str(yaml_str)?;

            let name = yaml
                .get("name")
                .and_then(|v| v.as_str())
                .map(String::from)
                .unwrap_or(default_name);

            let description = yaml
                .get("description")
                .and_then(|v| v.as_str())
                .map(String::from)
                .unwrap_or_default();

            let model = yaml
                .get("model")
                .and_then(|v| v.as_str())
                .map(String::from)
                .unwrap_or_else(|| "inherit".to_string());

            let reasoning_effort = yaml
                .get("reasoning_effort")
                .and_then(|v| v.as_str())
                .map(String::from)
                .unwrap_or_else(|| "medium".to_string());

            let tools = yaml
                .get("tools")
                .map(|v| match v {
                    serde_yaml::Value::String(s) => s.clone(),
                    serde_yaml::Value::Sequence(seq) => {
                        let items: Vec<String> = seq
                            .iter()
                            .filter_map(|i| i.as_str().map(String::from))
                            .collect();
                        format!("[{}]", items.join(", "))
                    }
                    _ => "read-only".to_string(),
                })
                .unwrap_or_else(|| "read-only".to_string());

            Ok((name, description, model, reasoning_effort, tools))
        } else {
            Ok((
                default_name,
                String::new(),
                "inherit".to_string(),
                "medium".to_string(),
                "read-only".to_string(),
            ))
        }
    }

    /// Format the result for display.
    pub fn format_result(&self, result: &DroidsResult) -> String {
        let mut output = String::new();

        // Built-in agents
        output.push_str("🤖 Built-in Agents:\n");
        for agent in &result.builtin_agents {
            let suffix = if agent.is_subagent { " (subagent)" } else { "" };
            output.push_str(&format!(
                "  @{:<16} {}{}\n",
                agent.name, agent.description, suffix
            ));
        }
        output.push('\n');

        if result.droids.is_empty() {
            output.push_str("No custom droids found.\n\n");
            output.push_str("Create droids in:\n");
            output.push_str("  - .cortex/droids/  (project-local)\n");
            output.push_str("  - ~/.config/cortex/droids/  (global)\n");
            return output;
        }

        output.push_str(&format!(
            "Found {} custom droid(s):\n\n",
            result.droids.len()
        ));

        // Group by project/global
        if result.has_project_droids {
            output.push_str("📁 Project Droids:\n");
            for droid in result.droids.iter().filter(|d| d.is_project_local) {
                output.push_str(&format!(
                    "  @{:<16} {} ({})\n",
                    droid.name, droid.description, droid.tools
                ));
            }
            output.push('\n');
        }

        if result.has_global_droids {
            output.push_str("🌐 Global Droids:\n");
            for droid in result.droids.iter().filter(|d| !d.is_project_local) {
                output.push_str(&format!(
                    "  @{:<16} {} ({})\n",
                    droid.name, droid.description, droid.tools
                ));
            }
        }

        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_droids_command_new() {
        let cmd = DroidsCommand::new();
        assert_eq!(std::mem::size_of_val(&cmd), 0);
    }

    #[test]
    fn test_format_empty_result() {
        let cmd = DroidsCommand::new();
        let result = DroidsResult {
            droids: vec![],
            has_project_droids: false,
            has_global_droids: false,
            builtin_agents: vec![],
        };

        let output = cmd.format_result(&result);
        assert!(output.contains("No custom droids found"));
    }

    #[test]
    fn test_format_with_droids() {
        let cmd = DroidsCommand::new();
        let result = DroidsResult {
            droids: vec![
                DroidInfo {
                    name: "reviewer".to_string(),
                    description: "Code reviewer".to_string(),
                    model: "gpt-4".to_string(),
                    reasoning_effort: "high".to_string(),
                    tools: "read-only".to_string(),
                    is_project_local: true,
                    source: "/project/.cortex/droids/reviewer.md".to_string(),
                },
                DroidInfo {
                    name: "helper".to_string(),
                    description: "General helper".to_string(),
                    model: "inherit".to_string(),
                    reasoning_effort: "medium".to_string(),
                    tools: "all".to_string(),
                    is_project_local: false,
                    source: "~/.config/cortex/droids/helper.md".to_string(),
                },
            ],
            has_project_droids: true,
            has_global_droids: true,
            builtin_agents: vec![BuiltinAgentInfo {
                name: "general".to_string(),
                description: "General purpose".to_string(),
                is_subagent: true,
            }],
        };

        let output = cmd.format_result(&result);
        assert!(output.contains("Found 2 custom droid(s)"));
        assert!(output.contains("Project Droids"));
        assert!(output.contains("Global Droids"));
        assert!(output.contains("@reviewer"));
        assert!(output.contains("@helper"));
        assert!(output.contains("Built-in Agents"));
        assert!(output.contains("@general"));
    }

    #[test]
    fn test_execute_with_droids() {
        let temp = TempDir::new().unwrap();
        let droids_dir = temp.path().join(".cortex/droids");
        std::fs::create_dir_all(&droids_dir).unwrap();

        std::fs::write(
            droids_dir.join("test-droid.md"),
            r#"---
name: test-droid
description: A test droid
model: gpt-4
reasoning_effort: high
tools: read-only
---

You are a test droid."#,
        )
        .unwrap();

        let cmd = DroidsCommand::new();
        let result = cmd.execute(Some(temp.path())).unwrap();

        assert_eq!(result.droids.len(), 1);
        assert!(result.has_project_droids);

        let droid = &result.droids[0];
        assert_eq!(droid.name, "test-droid");
        assert_eq!(droid.description, "A test droid");
        assert_eq!(droid.model, "gpt-4");
        assert_eq!(droid.reasoning_effort, "high");
        assert_eq!(droid.tools, "read-only");
    }

    #[test]
    fn test_parse_droid_frontmatter_no_yaml() {
        let cmd = DroidsCommand::new();
        let content = "Just a prompt without frontmatter.";
        let path = Path::new("/test/my-droid.md");

        let (name, desc, model, effort, tools) =
            cmd.parse_droid_frontmatter(content, path).unwrap();

        assert_eq!(name, "my-droid");
        assert!(desc.is_empty());
        assert_eq!(model, "inherit");
        assert_eq!(effort, "medium");
        assert_eq!(tools, "read-only");
    }
}
