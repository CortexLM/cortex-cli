//! MCP Registry Data Structures
//!
//! Core data types for representing MCP server entries in the registry.

use serde::{Deserialize, Serialize};
use std::fmt;

// ============================================================================
// Registry Data Structures
// ============================================================================

/// The MCP server registry containing all available server entries.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpRegistry {
    /// Registry schema version.
    pub version: String,
    /// List of registered MCP servers.
    pub servers: Vec<McpServerEntry>,
}

impl McpRegistry {
    /// Load the embedded registry data.
    ///
    /// This loads the pre-configured servers from the embedded JSON file.
    pub fn load() -> Self {
        let data = include_str!("registry.json");
        serde_json::from_str(data).expect("Invalid embedded registry data")
    }

    /// Filter servers by category.
    ///
    /// Returns all servers matching the specified category.
    pub fn by_category(&self, category: McpCategory) -> Vec<&McpServerEntry> {
        self.servers
            .iter()
            .filter(|s| s.category == category)
            .collect()
    }

    /// Search servers by name or description.
    ///
    /// Case-insensitive search that matches against both the name and description fields.
    pub fn search(&self, query: &str) -> Vec<&McpServerEntry> {
        let query = query.to_lowercase();
        self.servers
            .iter()
            .filter(|s| {
                s.name.to_lowercase().contains(&query)
                    || s.description.to_lowercase().contains(&query)
                    || s.id.to_lowercase().contains(&query)
            })
            .collect()
    }

    /// Search servers by multiple criteria.
    ///
    /// Supports filtering by category and text query simultaneously.
    pub fn search_filtered(
        &self,
        query: Option<&str>,
        category: Option<McpCategory>,
    ) -> Vec<&McpServerEntry> {
        self.servers
            .iter()
            .filter(|s| {
                // Category filter
                let category_match = category.map_or(true, |c| s.category == c);

                // Query filter
                let query_match = query.map_or(true, |q| {
                    let q = q.to_lowercase();
                    s.name.to_lowercase().contains(&q)
                        || s.description.to_lowercase().contains(&q)
                        || s.id.to_lowercase().contains(&q)
                });

                category_match && query_match
            })
            .collect()
    }

    /// Get a server by ID.
    pub fn get(&self, id: &str) -> Option<&McpServerEntry> {
        self.servers.iter().find(|s| s.id == id)
    }

    /// Get all unique categories with their server counts.
    pub fn categories(&self) -> Vec<(McpCategory, usize)> {
        let mut counts = std::collections::HashMap::new();
        for server in &self.servers {
            *counts.entry(server.category).or_insert(0) += 1;
        }

        let mut result: Vec<_> = counts.into_iter().collect();
        result.sort_by_key(|(cat, _)| *cat as u8);
        result
    }

    /// Get total number of servers in the registry.
    pub fn len(&self) -> usize {
        self.servers.len()
    }

    /// Check if the registry is empty.
    pub fn is_empty(&self) -> bool {
        self.servers.is_empty()
    }
}

impl Default for McpRegistry {
    fn default() -> Self {
        Self::load()
    }
}

/// A single MCP server entry in the registry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServerEntry {
    /// Unique identifier for the server.
    pub id: String,
    /// Human-readable name.
    pub name: String,
    /// Description of the server's functionality.
    pub description: String,
    /// Category for grouping related servers.
    pub category: McpCategory,
    /// Installation method configuration.
    pub install: InstallMethod,
    /// Optional configuration template for the server.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub config_template: Option<serde_json::Value>,
    /// Required environment variables.
    #[serde(default)]
    pub required_env: Vec<String>,
    /// Optional homepage URL for documentation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub homepage: Option<String>,
    /// Optional icon identifier.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// Optional list of tags for additional categorization.
    #[serde(default)]
    pub tags: Vec<String>,
}

impl McpServerEntry {
    /// Check if the server requires any environment variables.
    pub fn requires_env(&self) -> bool {
        !self.required_env.is_empty()
    }

    /// Get the installation command as a displayable string.
    pub fn install_command(&self) -> String {
        match &self.install {
            InstallMethod::Npx { package } => format!("npx -y {}", package),
            InstallMethod::Pip { package } => format!("python -m {}", package),
            InstallMethod::Docker { image } => format!("docker run -i --rm {}", image),
            InstallMethod::Uvx { package } => format!("uvx {}", package),
            InstallMethod::Binary { url } => format!("Binary from {}", url),
            InstallMethod::Custom { command, args } => {
                format!("{} {}", command, args.join(" "))
            }
        }
    }

    /// Get a formatted list of required environment variables.
    pub fn env_requirements(&self) -> String {
        if self.required_env.is_empty() {
            "None".to_string()
        } else {
            self.required_env.join(", ")
        }
    }
}

/// Categories for MCP servers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum McpCategory {
    /// Development tools (testing, CI/CD, code analysis).
    Development,
    /// Database and data storage solutions.
    Database,
    /// Security scanning and vulnerability tools.
    Security,
    /// Productivity and project management.
    Productivity,
    /// Communication and messaging platforms.
    Communication,
    /// Cloud services and infrastructure.
    Cloud,
    /// AI and machine learning tools.
    AI,
    /// Web services and APIs.
    Web,
    /// File and document management.
    Files,
    /// Utilities and general purpose tools.
    Other,
}

impl McpCategory {
    /// Get the display name for the category.
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Development => "Development",
            Self::Database => "Database",
            Self::Security => "Security",
            Self::Productivity => "Productivity",
            Self::Communication => "Communication",
            Self::Cloud => "Cloud",
            Self::AI => "AI & ML",
            Self::Web => "Web",
            Self::Files => "Files",
            Self::Other => "Other",
        }
    }

    /// Get the icon for the category.
    pub fn icon(&self) -> &'static str {
        match self {
            Self::Development => "🔧",
            Self::Database => "🗃️",
            Self::Security => "🔒",
            Self::Productivity => "📋",
            Self::Communication => "💬",
            Self::Cloud => "☁️",
            Self::AI => "🤖",
            Self::Web => "🌐",
            Self::Files => "📁",
            Self::Other => "📦",
        }
    }

    /// Get the short code for the category.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Development => "dev",
            Self::Database => "db",
            Self::Security => "sec",
            Self::Productivity => "prod",
            Self::Communication => "comm",
            Self::Cloud => "cloud",
            Self::AI => "ai",
            Self::Web => "web",
            Self::Files => "files",
            Self::Other => "other",
        }
    }

    /// Parse a category from a string code.
    pub fn from_code(code: &str) -> Option<Self> {
        match code.to_lowercase().as_str() {
            "dev" | "development" => Some(Self::Development),
            "db" | "database" => Some(Self::Database),
            "sec" | "security" => Some(Self::Security),
            "prod" | "productivity" => Some(Self::Productivity),
            "comm" | "communication" => Some(Self::Communication),
            "cloud" => Some(Self::Cloud),
            "ai" | "ml" => Some(Self::AI),
            "web" => Some(Self::Web),
            "files" | "file" => Some(Self::Files),
            "other" => Some(Self::Other),
            _ => None,
        }
    }

    /// Get all category variants.
    pub fn all() -> &'static [McpCategory] {
        &[
            Self::Development,
            Self::Database,
            Self::Security,
            Self::Productivity,
            Self::Communication,
            Self::Cloud,
            Self::AI,
            Self::Web,
            Self::Files,
            Self::Other,
        ]
    }
}

impl fmt::Display for McpCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.icon(), self.display_name())
    }
}

/// Installation method for an MCP server.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum InstallMethod {
    /// Install via npx (Node.js package runner).
    Npx {
        /// NPM package name.
        package: String,
    },
    /// Install via pip (Python package manager).
    Pip {
        /// Python package name.
        package: String,
    },
    /// Run via Docker container.
    Docker {
        /// Docker image name.
        image: String,
    },
    /// Install via uvx (Python tool runner).
    Uvx {
        /// Package name for uvx.
        package: String,
    },
    /// Download a binary from URL.
    Binary {
        /// URL to download the binary from.
        url: String,
    },
    /// Custom command execution.
    Custom {
        /// Command to execute.
        command: String,
        /// Arguments for the command.
        #[serde(default)]
        args: Vec<String>,
    },
}

impl InstallMethod {
    /// Get the command that will be executed for this installation method.
    pub fn command(&self) -> &str {
        match self {
            Self::Npx { .. } => "npx",
            Self::Pip { .. } => "python",
            Self::Docker { .. } => "docker",
            Self::Uvx { .. } => "uvx",
            Self::Binary { .. } => "binary",
            Self::Custom { command, .. } => command,
        }
    }

    /// Get the arguments for the installation command.
    pub fn args(&self) -> Vec<String> {
        match self {
            Self::Npx { package } => vec!["-y".to_string(), package.clone()],
            Self::Pip { package } => vec!["-m".to_string(), package.clone()],
            Self::Docker { image } => vec![
                "run".to_string(),
                "-i".to_string(),
                "--rm".to_string(),
                image.clone(),
            ],
            Self::Uvx { package } => vec![package.clone()],
            Self::Binary { url } => vec![url.clone()],
            Self::Custom { args, .. } => args.clone(),
        }
    }

    /// Get the method type as a string.
    pub fn method_type(&self) -> &'static str {
        match self {
            Self::Npx { .. } => "npx",
            Self::Pip { .. } => "pip",
            Self::Docker { .. } => "docker",
            Self::Uvx { .. } => "uvx",
            Self::Binary { .. } => "binary",
            Self::Custom { .. } => "custom",
        }
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_registry_load() {
        let registry = McpRegistry::load();
        assert!(!registry.servers.is_empty(), "Registry should have servers");
        assert!(!registry.version.is_empty(), "Registry should have version");
    }

    #[test]
    fn test_registry_search() {
        let registry = McpRegistry::load();
        let results = registry.search("database");
        assert!(!results.is_empty(), "Should find database-related servers");
    }

    #[test]
    fn test_registry_by_category() {
        let registry = McpRegistry::load();
        let dev_servers = registry.by_category(McpCategory::Development);
        assert!(
            dev_servers
                .iter()
                .all(|s| s.category == McpCategory::Development),
            "All filtered servers should be in Development category"
        );
    }

    #[test]
    fn test_registry_get_by_id() {
        let registry = McpRegistry::load();
        let server = registry.get("filesystem");
        assert!(server.is_some(), "Should find filesystem server");
    }

    #[test]
    fn test_category_from_code() {
        assert_eq!(
            McpCategory::from_code("dev"),
            Some(McpCategory::Development)
        );
        assert_eq!(McpCategory::from_code("db"), Some(McpCategory::Database));
        assert_eq!(McpCategory::from_code("unknown"), None);
    }

    #[test]
    fn test_install_method_args() {
        let npx = InstallMethod::Npx {
            package: "@test/package".to_string(),
        };
        let args = npx.args();
        assert_eq!(args, vec!["-y", "@test/package"]);

        let docker = InstallMethod::Docker {
            image: "test-image:latest".to_string(),
        };
        let args = docker.args();
        assert_eq!(args, vec!["run", "-i", "--rm", "test-image:latest"]);
    }

    #[test]
    fn test_server_entry_env_requirements() {
        let entry = McpServerEntry {
            id: "test".to_string(),
            name: "Test".to_string(),
            description: "Test server".to_string(),
            category: McpCategory::Development,
            install: InstallMethod::Npx {
                package: "test".to_string(),
            },
            config_template: None,
            required_env: vec!["API_KEY".to_string(), "SECRET".to_string()],
            homepage: None,
            icon: None,
            tags: vec![],
        };

        assert!(entry.requires_env());
        assert_eq!(entry.env_requirements(), "API_KEY, SECRET");
    }

    #[test]
    fn test_category_display() {
        assert_eq!(McpCategory::Development.display_name(), "Development");
        assert_eq!(McpCategory::Database.icon(), "🗃️");
        assert_eq!(McpCategory::Security.code(), "sec");
    }
}
