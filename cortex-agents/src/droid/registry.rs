//! Droid registry for managing loaded droids.

use std::collections::HashMap;

use crate::agent::AgentInfo;
use crate::permission::PermissionConfig;
use crate::AgentMode;

use super::config::{DroidConfig, ToolCategory, ToolsConfig};

/// Registry of droids.
pub struct DroidRegistry {
    /// Map of droid names to configurations.
    droids: HashMap<String, DroidConfig>,
}

impl Default for DroidRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl DroidRegistry {
    /// Create a new empty registry.
    pub fn new() -> Self {
        Self {
            droids: HashMap::new(),
        }
    }

    /// Create a registry from a list of droids.
    pub fn from_droids(droids: impl IntoIterator<Item = DroidConfig>) -> Self {
        let mut registry = Self::new();
        for droid in droids {
            registry.register(droid);
        }
        registry
    }

    /// Register a droid.
    pub fn register(&mut self, droid: DroidConfig) {
        self.droids.insert(droid.name.clone(), droid);
    }

    /// Unregister a droid by name.
    pub fn unregister(&mut self, name: &str) -> Option<DroidConfig> {
        self.droids.remove(name)
    }

    /// Get a droid by name.
    pub fn get(&self, name: &str) -> Option<&DroidConfig> {
        self.droids.get(name)
    }

    /// Get a mutable reference to a droid by name.
    pub fn get_mut(&mut self, name: &str) -> Option<&mut DroidConfig> {
        self.droids.get_mut(name)
    }

    /// Check if a droid exists.
    pub fn contains(&self, name: &str) -> bool {
        self.droids.contains_key(name)
    }

    /// List all droids.
    pub fn list(&self) -> impl Iterator<Item = &DroidConfig> {
        self.droids.values()
    }

    /// List visible droids (not hidden).
    pub fn list_visible(&self) -> impl Iterator<Item = &DroidConfig> {
        self.droids.values().filter(|d| !d.hidden)
    }

    /// Get the number of droids.
    pub fn len(&self) -> usize {
        self.droids.len()
    }

    /// Check if the registry is empty.
    pub fn is_empty(&self) -> bool {
        self.droids.is_empty()
    }

    /// Get droid names.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.droids.keys().map(String::as_str)
    }

    /// Clear all droids.
    pub fn clear(&mut self) {
        self.droids.clear();
    }

    /// Find droids by prefix (for autocompletion).
    pub fn find_by_prefix(&self, prefix: &str) -> Vec<&DroidConfig> {
        let prefix_lower = prefix.to_lowercase();
        self.droids
            .values()
            .filter(|d| d.name.to_lowercase().starts_with(&prefix_lower))
            .collect()
    }

    /// Search droids by name or description.
    pub fn search(&self, query: &str) -> Vec<&DroidConfig> {
        let query_lower = query.to_lowercase();
        self.droids
            .values()
            .filter(|d| {
                d.name.to_lowercase().contains(&query_lower)
                    || d.description.to_lowercase().contains(&query_lower)
            })
            .collect()
    }

    /// Convert a droid to AgentInfo for use with the agent system.
    pub fn to_agent_info(&self, name: &str) -> Option<AgentInfo> {
        self.get(name).map(droid_to_agent_info)
    }

    /// Convert all droids to AgentInfo.
    pub fn to_agent_infos(&self) -> Vec<AgentInfo> {
        self.droids.values().map(droid_to_agent_info).collect()
    }
}

/// Convert a DroidConfig to AgentInfo.
fn droid_to_agent_info(droid: &DroidConfig) -> AgentInfo {
    let mut info = AgentInfo::new(&droid.name)
        .with_display_name(&droid.name)
        .with_mode(AgentMode::Subagent);

    // Description
    if !droid.description.is_empty() {
        info = info.with_description(&droid.description);
    }

    // Prompt
    if !droid.prompt.is_empty() {
        info = info.with_prompt(&droid.prompt);
    }

    // Model (only if not inheriting)
    if !droid.inherits_model() {
        info = info.with_model(&droid.model);
    }

    // Temperature
    let temp = droid
        .temperature
        .unwrap_or_else(|| droid.reasoning_effort.suggested_temperature());
    info = info.with_temperature(temp);

    // Max steps
    let max_steps = droid
        .max_steps
        .unwrap_or_else(|| droid.reasoning_effort.suggested_max_steps());
    info = info.with_max_steps(max_steps);

    // Color
    if let Some(ref color) = droid.color {
        info = info.with_color(color);
    }

    // Hidden
    if droid.hidden {
        info = info.hidden();
    }

    // Permission config based on tools
    let permission = tools_to_permission(&droid.tools);
    info = info.with_permission(permission);

    // Disable tools not in the allowed list
    let allowed = droid.tools.allowed_tools();
    let all_tools = ToolCategory::All.tools();

    for tool in all_tools {
        if !allowed.iter().any(|t| t.eq_ignore_ascii_case(tool)) {
            info = info.disable_tool(tool.to_lowercase());
        }
    }

    info
}

/// Convert tools config to permission config.
fn tools_to_permission(tools: &ToolsConfig) -> PermissionConfig {
    match tools {
        ToolsConfig::Category(cat) => match cat {
            ToolCategory::ReadOnly => PermissionConfig::read_only(),
            ToolCategory::Edit | ToolCategory::Execute | ToolCategory::All => {
                PermissionConfig::full_access()
            }
            ToolCategory::Web | ToolCategory::Mcp => PermissionConfig::read_only(),
        },
        ToolsConfig::List(list) => {
            // Check if any edit/execute tools are in the list
            let has_edit = list.iter().any(|t| {
                let t_lower = t.to_lowercase();
                t_lower == "create" || t_lower == "edit" || t_lower == "applypatch"
            });
            let has_execute = list.iter().any(|t| t.to_lowercase() == "execute");

            if has_edit || has_execute {
                PermissionConfig::full_access()
            } else {
                PermissionConfig::read_only()
            }
        }
    }
}

impl IntoIterator for DroidRegistry {
    type Item = DroidConfig;
    type IntoIter = std::collections::hash_map::IntoValues<String, DroidConfig>;

    fn into_iter(self) -> Self::IntoIter {
        self.droids.into_values()
    }
}

impl<'a> IntoIterator for &'a DroidRegistry {
    type Item = &'a DroidConfig;
    type IntoIter = std::collections::hash_map::Values<'a, String, DroidConfig>;

    fn into_iter(self) -> Self::IntoIter {
        self.droids.values()
    }
}

impl FromIterator<DroidConfig> for DroidRegistry {
    fn from_iter<I: IntoIterator<Item = DroidConfig>>(iter: I) -> Self {
        Self::from_droids(iter)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::droid::ReasoningEffort;

    fn make_droid(name: &str) -> DroidConfig {
        DroidConfig::new(name)
            .with_description(format!("Description for {}", name))
            .with_prompt(format!("Prompt for {}", name))
    }

    #[test]
    fn test_registry_new() {
        let registry = DroidRegistry::new();
        assert!(registry.is_empty());
        assert_eq!(registry.len(), 0);
    }

    #[test]
    fn test_registry_register() {
        let mut registry = DroidRegistry::new();
        registry.register(make_droid("test"));

        assert!(!registry.is_empty());
        assert_eq!(registry.len(), 1);
        assert!(registry.contains("test"));
    }

    #[test]
    fn test_registry_get() {
        let mut registry = DroidRegistry::new();
        registry.register(make_droid("test"));

        let droid = registry.get("test");
        assert!(droid.is_some());
        assert_eq!(droid.unwrap().name, "test");

        assert!(registry.get("nonexistent").is_none());
    }

    #[test]
    fn test_registry_unregister() {
        let mut registry = DroidRegistry::new();
        registry.register(make_droid("test"));

        let removed = registry.unregister("test");
        assert!(removed.is_some());
        assert!(registry.is_empty());
    }

    #[test]
    fn test_registry_list() {
        let mut registry = DroidRegistry::new();
        registry.register(make_droid("a"));
        registry.register(make_droid("b"));
        registry.register(make_droid("c"));

        let list: Vec<_> = registry.list().collect();
        assert_eq!(list.len(), 3);
    }

    #[test]
    fn test_registry_list_visible() {
        let mut registry = DroidRegistry::new();
        registry.register(make_droid("visible"));
        registry.register(make_droid("hidden").hidden());

        let visible: Vec<_> = registry.list_visible().collect();
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].name, "visible");
    }

    #[test]
    fn test_registry_find_by_prefix() {
        let mut registry = DroidRegistry::new();
        registry.register(make_droid("build"));
        registry.register(make_droid("bump"));
        registry.register(make_droid("test"));

        let found = registry.find_by_prefix("bu");
        assert_eq!(found.len(), 2);

        let found = registry.find_by_prefix("te");
        assert_eq!(found.len(), 1);
    }

    #[test]
    fn test_registry_search() {
        let mut registry = DroidRegistry::new();
        registry.register(DroidConfig::new("reviewer").with_description("Code review helper"));
        registry.register(DroidConfig::new("builder").with_description("Build system helper"));

        let found = registry.search("review");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "reviewer");

        let found = registry.search("helper");
        assert_eq!(found.len(), 2);
    }

    #[test]
    fn test_to_agent_info() {
        let mut registry = DroidRegistry::new();
        registry.register(
            DroidConfig::new("test-droid")
                .with_description("A test droid")
                .with_prompt("You are a test droid")
                .with_model("gpt-4")
                .with_reasoning_effort(ReasoningEffort::High)
                .with_tools(ToolsConfig::read_only())
                .with_temperature(0.8)
                .with_max_steps(25)
                .with_color("#ff0000"),
        );

        let info = registry.to_agent_info("test-droid");
        assert!(info.is_some());

        let info = info.unwrap();
        assert_eq!(info.name, "test-droid");
        assert_eq!(info.description.as_deref(), Some("A test droid"));
        assert_eq!(info.prompt.as_deref(), Some("You are a test droid"));
        assert_eq!(info.model.as_deref(), Some("gpt-4"));
        assert_eq!(info.temperature, Some(0.8));
        assert_eq!(info.max_steps, Some(25));
        assert_eq!(info.color.as_deref(), Some("#ff0000"));
        assert_eq!(info.mode, AgentMode::Subagent);
    }

    #[test]
    fn test_to_agent_info_inherit_model() {
        let mut registry = DroidRegistry::new();
        registry.register(DroidConfig::new("test").with_model("inherit"));

        let info = registry.to_agent_info("test").unwrap();
        assert!(info.model.is_none()); // Should not have a model set
    }

    #[test]
    fn test_tools_to_permission() {
        // Read-only should have read_only permission
        let perm = tools_to_permission(&ToolsConfig::read_only());
        assert!(perm.edit.is_denied());

        // All should have full_access
        let perm = tools_to_permission(&ToolsConfig::all());
        assert!(perm.edit.is_allowed());

        // Custom with edit should have full_access
        let perm = tools_to_permission(&ToolsConfig::custom(["Read", "Edit"]));
        assert!(perm.edit.is_allowed());

        // Custom without edit should be read_only
        let perm = tools_to_permission(&ToolsConfig::custom(["Read", "Grep"]));
        assert!(perm.edit.is_denied());
    }

    #[test]
    fn test_from_iterator() {
        let droids = vec![make_droid("a"), make_droid("b")];
        let registry: DroidRegistry = droids.into_iter().collect();

        assert_eq!(registry.len(), 2);
        assert!(registry.contains("a"));
        assert!(registry.contains("b"));
    }
}
