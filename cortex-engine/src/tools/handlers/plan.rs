//! Plan tool handler.
//!
//! Presents comprehensive implementation plans with multi-agent analysis for user approval.

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::ToolHandler;
use crate::error::Result;
use crate::tools::context::ToolContext;
use crate::tools::spec::{ToolMetadata, ToolResult};

/// Plan task item with detailed analysis.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanTask {
    pub id: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default = "default_status")]
    pub status: PlanTaskStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtasks: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dependencies: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub estimated_time: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub complexity: Option<String>,
}

fn default_status() -> PlanTaskStatus {
    PlanTaskStatus::Pending
}

/// Plan task status.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PlanTaskStatus {
    #[default]
    Pending,
    InProgress,
    Completed,
}

/// Agent analysis report.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentAnalysis {
    pub agent: String,
    pub role: String,
    pub findings: Vec<String>,
    pub recommendations: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub risk_level: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub priority_items: Option<Vec<String>>,
}

/// Plan handler for presenting implementation plans.
pub struct PlanHandler;

impl PlanHandler {
    pub fn new() -> Self {
        Self
    }
}

impl Default for PlanHandler {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl ToolHandler for PlanHandler {
    fn name(&self) -> &str {
        "Plan"
    }

    async fn execute(&self, arguments: Value, _context: &ToolContext) -> Result<ToolResult> {
        let title = arguments
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("Implementation Plan");

        let description = arguments
            .get("description")
            .and_then(|v| v.as_str())
            .unwrap_or("");

        let tasks = arguments.get("tasks").cloned().unwrap_or(json!([]));
        let files_to_modify = arguments
            .get("files_to_modify")
            .cloned()
            .unwrap_or(json!([]));
        let estimated_changes = arguments
            .get("estimated_changes")
            .and_then(|v| v.as_str())
            .unwrap_or("");

        // New comprehensive fields
        let agent_analyses = arguments
            .get("agent_analyses")
            .cloned()
            .unwrap_or(json!([]));
        let use_cases = arguments.get("use_cases").cloned().unwrap_or(json!([]));
        let tech_stack = arguments.get("tech_stack").cloned().unwrap_or(json!([]));
        let architecture = arguments
            .get("architecture")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let timeline = arguments
            .get("timeline")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let risks = arguments.get("risks").cloned().unwrap_or(json!([]));
        let success_criteria = arguments
            .get("success_criteria")
            .cloned()
            .unwrap_or(json!([]));

        // Create comprehensive plan data structure
        let plan_data = json!({
            "type": "plan",
            "title": title,
            "description": description,
            "tasks": tasks,
            "files_to_modify": files_to_modify,
            "estimated_changes": estimated_changes,
            "agent_analyses": agent_analyses,
            "use_cases": use_cases,
            "tech_stack": tech_stack,
            "architecture": architecture,
            "timeline": timeline,
            "risks": risks,
            "success_criteria": success_criteria,
            "status": "pending_approval"
        });

        // Format output as readable markdown
        let mut output = format!("# {}\n\n", title);
        output.push_str(&format!("{}\n\n", description));

        // Architecture
        if !architecture.is_empty() {
            output.push_str("## Architecture\n\n");
            output.push_str(&format!("{}\n\n", architecture));
        }

        // Tech Stack
        if let Some(stack) = tech_stack.as_array() {
            if !stack.is_empty() {
                output.push_str("## Tech Stack\n\n");
                for tech in stack {
                    if let Some(t) = tech.as_str() {
                        output.push_str(&format!("- {}\n", t));
                    }
                }
                output.push('\n');
            }
        }

        // Tasks
        if let Some(tasks_arr) = tasks.as_array() {
            output.push_str("## Tasks\n\n");
            for task in tasks_arr {
                let task_title = task.get("title").and_then(|v| v.as_str()).unwrap_or("Task");
                let task_desc = task.get("description").and_then(|v| v.as_str());
                let complexity = task.get("complexity").and_then(|v| v.as_str());
                let est_time = task.get("estimated_time").and_then(|v| v.as_str());

                output.push_str(&format!("### {}\n", task_title));
                if let Some(desc) = task_desc {
                    output.push_str(&format!("{}\n", desc));
                }
                if complexity.is_some() || est_time.is_some() {
                    output.push_str(&format!(
                        "*Complexity: {} | Time: {}*\n",
                        complexity.unwrap_or("N/A"),
                        est_time.unwrap_or("N/A")
                    ));
                }

                // Subtasks
                if let Some(subtasks) = task.get("subtasks").and_then(|v| v.as_array()) {
                    for st in subtasks {
                        if let Some(s) = st.as_str() {
                            output.push_str(&format!("  - [ ] {}\n", s));
                        }
                    }
                }
                output.push('\n');
            }
        }

        // Use Cases
        if let Some(cases) = use_cases.as_array() {
            if !cases.is_empty() {
                output.push_str("## Use Cases\n\n");
                for case in cases {
                    if let Some(c) = case.as_str() {
                        output.push_str(&format!("- {}\n", c));
                    } else if let Some(obj) = case.as_object() {
                        let name = obj.get("name").and_then(|v| v.as_str()).unwrap_or("Case");
                        let desc = obj
                            .get("description")
                            .and_then(|v| v.as_str())
                            .unwrap_or("");
                        output.push_str(&format!("- **{}**: {}\n", name, desc));
                    }
                }
                output.push('\n');
            }
        }

        // Agent Analyses
        if let Some(analyses) = agent_analyses.as_array() {
            if !analyses.is_empty() {
                output.push_str("## Expert Analyses\n\n");
                for analysis in analyses {
                    let agent = analysis
                        .get("agent")
                        .and_then(|v| v.as_str())
                        .unwrap_or("Agent");
                    let role = analysis.get("role").and_then(|v| v.as_str()).unwrap_or("");
                    let risk = analysis.get("risk_level").and_then(|v| v.as_str());

                    output.push_str(&format!("### {} ({})\n", agent, role));
                    if let Some(r) = risk {
                        output.push_str(&format!("*Risk Level: {}*\n\n", r));
                    }

                    if let Some(findings) = analysis.get("findings").and_then(|v| v.as_array()) {
                        output.push_str("**Findings:**\n");
                        for f in findings {
                            if let Some(s) = f.as_str() {
                                output.push_str(&format!("- {}\n", s));
                            }
                        }
                    }

                    if let Some(recs) = analysis.get("recommendations").and_then(|v| v.as_array()) {
                        output.push_str("\n**Recommendations:**\n");
                        for r in recs {
                            if let Some(s) = r.as_str() {
                                output.push_str(&format!("- {}\n", s));
                            }
                        }
                    }
                    output.push('\n');
                }
            }
        }

        // Risks
        if let Some(risk_list) = risks.as_array() {
            if !risk_list.is_empty() {
                output.push_str("## Risks & Mitigations\n\n");
                for risk in risk_list {
                    if let Some(r) = risk.as_str() {
                        output.push_str(&format!("- {}\n", r));
                    } else if let Some(obj) = risk.as_object() {
                        let name = obj.get("risk").and_then(|v| v.as_str()).unwrap_or("Risk");
                        let mitigation =
                            obj.get("mitigation").and_then(|v| v.as_str()).unwrap_or("");
                        let level = obj
                            .get("level")
                            .and_then(|v| v.as_str())
                            .unwrap_or("medium");
                        output.push_str(&format!(
                            "- **[{}]** {}\n  *Mitigation:* {}\n",
                            level.to_uppercase(),
                            name,
                            mitigation
                        ));
                    }
                }
                output.push('\n');
            }
        }

        // Files to Modify
        if let Some(files) = files_to_modify.as_array() {
            if !files.is_empty() {
                output.push_str("## Files to Modify\n\n");
                for file in files {
                    if let Some(f) = file.as_str() {
                        output.push_str(&format!("- `{}`\n", f));
                    }
                }
                output.push('\n');
            }
        }

        // Success Criteria
        if let Some(criteria) = success_criteria.as_array() {
            if !criteria.is_empty() {
                output.push_str("## Success Criteria\n\n");
                for c in criteria {
                    if let Some(s) = c.as_str() {
                        output.push_str(&format!("- [ ] {}\n", s));
                    }
                }
                output.push('\n');
            }
        }

        // Timeline and estimates
        if !timeline.is_empty() || !estimated_changes.is_empty() {
            output.push_str("## Estimates\n\n");
            if !timeline.is_empty() {
                output.push_str(&format!("**Timeline:** {}\n", timeline));
            }
            if !estimated_changes.is_empty() {
                output.push_str(&format!("**Scope:** {}\n", estimated_changes));
            }
        }

        Ok(ToolResult::success(output).with_metadata(ToolMetadata {
            duration_ms: 0,
            exit_code: None,
            files_modified: vec![],
            data: Some(plan_data),
        }))
    }
}
