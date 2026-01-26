//! Skills system for Cortex CLI.
//!
//! Skills are modular capabilities that extend the agent's functionality.
//! Each skill consists of a SKILL.md file with YAML frontmatter and Markdown instructions.
//!
//! Skills can be stored in:
//! - Personal skills: ~/.cortex/skills/
//! - Project skills: .cortex/skills/
//! - Plugin skills: bundled with installed plugins
//!
//! Skills are model-invoked - the agent autonomously decides when to use them
//! based on the request and the skill's description.
//!
//! Optional SKILL.toml files can provide additional interface metadata for UI
//! presentation including display names, icons, brand colors, and default prompts.

mod injection;
mod manager;
mod render;

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;

use crate::error::{CortexError, Result};

// Re-export manager types
pub use manager::{
    SkillLoadError, SkillLoadOutcome, SkillsManager, get_skills_manager, init_skills_manager,
    is_skills_manager_initialized, try_get_skills_manager,
};

// Re-export render types
pub use render::{render_skills_section, render_skills_section_detailed};

// Re-export injection types
pub use injection::{
    InjectedSkill, SkillInjections, build_skill_injections, build_skill_injections_from_refs,
    format_injections_for_context,
};

/// Constants for validation limits
const MAX_NAME_LEN: usize = 64;
const MAX_DESCRIPTION_LEN: usize = 1024;
const MAX_SHORT_DESCRIPTION_LEN: usize = MAX_DESCRIPTION_LEN;
const MAX_DEFAULT_PROMPT_LEN: usize = MAX_DESCRIPTION_LEN;

/// SKILL.toml filename constant
const SKILLS_TOML_FILENAME: &str = "SKILL.toml";

/// Skill interface metadata for UI presentation.
///
/// This is loaded from an optional SKILL.toml file in the skill directory.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillInterface {
    /// Display name for the skill in UIs.
    pub display_name: Option<String>,
    /// Short description for compact UI views.
    pub short_description: Option<String>,
    /// Path to small icon (relative to skill's assets/ directory).
    pub icon_small: Option<PathBuf>,
    /// Path to large icon (relative to skill's assets/ directory).
    pub icon_large: Option<PathBuf>,
    /// Brand color in #RRGGBB format.
    pub brand_color: Option<String>,
    /// Default prompt to use when invoking the skill.
    pub default_prompt: Option<String>,
}

impl SkillInterface {
    /// Returns true if any field has a value.
    pub fn has_fields(&self) -> bool {
        self.display_name.is_some()
            || self.short_description.is_some()
            || self.icon_small.is_some()
            || self.icon_large.is_some()
            || self.brand_color.is_some()
            || self.default_prompt.is_some()
    }
}

/// Internal struct for parsing SKILL.toml
#[derive(Debug, Default, Deserialize)]
struct SkillToml {
    #[serde(default)]
    interface: Option<InterfaceToml>,
}

/// Internal struct for parsing interface section in SKILL.toml
#[derive(Debug, Default, Deserialize)]
struct InterfaceToml {
    display_name: Option<String>,
    short_description: Option<String>,
    icon_small: Option<PathBuf>,
    icon_large: Option<PathBuf>,
    brand_color: Option<String>,
    default_prompt: Option<String>,
}

/// Internal struct for parsing YAML frontmatter with metadata section
#[derive(Debug, Deserialize)]
struct SkillFrontmatter {
    name: String,
    description: String,
    #[serde(default, alias = "allowed-tools")]
    allowed_tools: Option<Vec<String>>,
    version: Option<String>,
    author: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    metadata: SkillFrontmatterMetadata,
}

/// Metadata section within YAML frontmatter
#[derive(Debug, Default, Deserialize)]
struct SkillFrontmatterMetadata {
    #[serde(default, rename = "short-description")]
    short_description: Option<String>,
}

/// Skill metadata from YAML frontmatter.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillMetadata {
    /// Skill name (lowercase, hyphens, max 64 chars).
    pub name: String,
    /// Brief description of what the skill does and when to use it.
    pub description: String,
    /// Optional short description for compact UI views.
    #[serde(default)]
    pub short_description: Option<String>,
    /// Optional list of allowed tools when this skill is active.
    #[serde(default, alias = "allowed-tools")]
    pub allowed_tools: Option<Vec<String>>,
    /// Optional version string.
    pub version: Option<String>,
    /// Optional author.
    pub author: Option<String>,
    /// Optional tags for categorization.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Optional interface metadata from SKILL.toml.
    #[serde(default)]
    pub interface: Option<SkillInterface>,
}

impl SkillMetadata {
    /// Validate the metadata.
    pub fn validate(&self) -> Result<()> {
        // Name validation: lowercase, hyphens, numbers only, max 64 chars
        if self.name.is_empty() || self.name.len() > MAX_NAME_LEN {
            return Err(CortexError::InvalidInput(format!(
                "Skill name must be 1-{MAX_NAME_LEN} characters"
            )));
        }

        if !self
            .name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c == '-' || c.is_ascii_digit())
        {
            return Err(CortexError::InvalidInput(
                "Skill name must contain only lowercase letters, numbers, and hyphens".to_string(),
            ));
        }

        // Description validation: max 1024 chars
        if self.description.len() > MAX_DESCRIPTION_LEN {
            return Err(CortexError::InvalidInput(format!(
                "Skill description must be at most {MAX_DESCRIPTION_LEN} characters"
            )));
        }

        // Short description validation: max 1024 chars
        if let Some(ref short_desc) = self.short_description {
            if short_desc.len() > MAX_SHORT_DESCRIPTION_LEN {
                return Err(CortexError::InvalidInput(format!(
                    "Skill short_description must be at most {MAX_SHORT_DESCRIPTION_LEN} characters"
                )));
            }
        }

        Ok(())
    }
}

/// A loaded skill with metadata and content.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Skill {
    /// Skill metadata from frontmatter.
    pub metadata: SkillMetadata,
    /// Markdown content (instructions).
    pub content: String,
    /// Path to the skill directory.
    pub path: PathBuf,
    /// Scope/source of the skill (determines priority).
    pub scope: SkillScope,
    /// Supporting files in the skill directory.
    #[serde(default)]
    pub supporting_files: Vec<String>,
}

impl Skill {
    /// Get the skill's ID (same as name).
    pub fn id(&self) -> &str {
        &self.metadata.name
    }

    /// Check if this skill allows a specific tool.
    pub fn allows_tool(&self, tool_name: &str) -> bool {
        match &self.metadata.allowed_tools {
            Some(tools) => tools.iter().any(|t| t == tool_name),
            None => true, // No restriction means all tools allowed
        }
    }

    /// Get the full instructions including any referenced files.
    pub fn get_instructions(&self) -> String {
        self.content.clone()
    }

    /// Read a supporting file from the skill directory.
    pub fn read_supporting_file(&self, filename: &str) -> Result<String> {
        let file_path = self.path.join(filename);
        if !file_path.exists() {
            return Err(CortexError::NotFound(format!(
                "Supporting file not found: {filename}"
            )));
        }
        std::fs::read_to_string(&file_path).map_err(std::convert::Into::into)
    }

    /// Get the display name, falling back to the skill name.
    pub fn display_name(&self) -> &str {
        self.metadata
            .interface
            .as_ref()
            .and_then(|i| i.display_name.as_deref())
            .unwrap_or(&self.metadata.name)
    }

    /// Get the short description for compact UI views.
    pub fn short_description(&self) -> Option<&str> {
        // Priority: interface.short_description > metadata.short_description
        self.metadata
            .interface
            .as_ref()
            .and_then(|i| i.short_description.as_deref())
            .or(self.metadata.short_description.as_deref())
    }
}

/// Scope/source of a skill with hierarchical priority.
///
/// Skills can be loaded from multiple locations with different priorities.
/// Lower priority values take precedence (Repo overrides User, etc.).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillScope {
    /// Repository skill from .cortex/skills/ (highest priority)
    Repo,
    /// User skill from ~/.cortex/skills/
    User,
    /// Bundled system skills
    System,
    /// Admin skills from /etc/cortex/skills/ (Unix only, lowest priority)
    Admin,
}

impl SkillScope {
    /// Get the priority of this scope (lower = higher priority).
    ///
    /// Repo skills (0) override User skills (1) which override System (2) which override Admin (3).
    pub fn priority(&self) -> u8 {
        match self {
            Self::Repo => 0,
            Self::User => 1,
            Self::System => 2,
            Self::Admin => 3,
        }
    }
}

impl std::fmt::Display for SkillScope {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Repo => write!(f, "repo"),
            Self::User => write!(f, "user"),
            Self::System => write!(f, "system"),
            Self::Admin => write!(f, "admin"),
        }
    }
}

/// Legacy alias for backward compatibility.
#[deprecated(since = "1.0.0", note = "Use SkillScope instead")]
pub type SkillSource = SkillScope;

/// Skill registry that manages discovery and loading of skills.
pub struct SkillRegistry {
    /// Loaded skills by name.
    skills: RwLock<HashMap<String, Skill>>,
    /// User skills directory (~/.cortex/skills/).
    user_dir: PathBuf,
    /// Repository skills directory (.cortex/skills/).
    repo_dir: Option<PathBuf>,
    /// System skills directories (bundled).
    system_dirs: Vec<PathBuf>,
    /// Admin skills directory (/etc/cortex/skills/ - Unix only).
    admin_dir: Option<PathBuf>,
}

impl SkillRegistry {
    /// Create a new skill registry.
    pub fn new(cortex_home: &Path, project_root: Option<&Path>) -> Self {
        let user_dir = cortex_home.join("skills");
        let repo_dir = project_root.map(|p| p.join(".cortex").join("skills"));

        // Admin directory only on Unix systems
        #[cfg(unix)]
        let admin_dir = Some(PathBuf::from("/etc/cortex/skills"));
        #[cfg(not(unix))]
        let admin_dir: Option<PathBuf> = None;

        Self {
            skills: RwLock::new(HashMap::new()),
            user_dir,
            repo_dir,
            system_dirs: Vec::new(),
            admin_dir,
        }
    }

    /// Add a system skills directory (bundled plugins).
    pub fn add_system_dir(&mut self, dir: PathBuf) {
        self.system_dirs.push(dir);
    }

    /// Add a plugin skills directory (legacy alias for add_system_dir).
    #[deprecated(since = "1.0.0", note = "Use add_system_dir instead")]
    pub fn add_plugin_dir(&mut self, dir: PathBuf) {
        self.add_system_dir(dir);
    }

    /// Scan and load all available skills.
    ///
    /// Skills are scanned in priority order (lowest priority first so higher priority overwrites):
    /// Admin (3) -> System (2) -> User (1) -> Repo (0)
    pub async fn scan(&self) -> Result<Vec<Skill>> {
        let mut all_skills = Vec::new();

        // Scan in reverse priority order (lowest priority first)
        // This ensures higher priority skills overwrite lower priority ones in the registry

        // 4. Admin skills (lowest priority, Unix only)
        if let Some(ref admin_dir) = self.admin_dir {
            if admin_dir.exists() {
                let skills = self.scan_directory(admin_dir, SkillScope::Admin)?;
                all_skills.extend(skills);
            }
        }

        // 3. System/plugin skills
        for system_dir in &self.system_dirs {
            if system_dir.exists() {
                let skills = self.scan_directory(system_dir, SkillScope::System)?;
                all_skills.extend(skills);
            }
        }

        // 2. User skills
        if self.user_dir.exists() {
            let skills = self.scan_directory(&self.user_dir, SkillScope::User)?;
            all_skills.extend(skills);
        }

        // 1. Repo skills (highest priority)
        if let Some(ref repo_dir) = self.repo_dir {
            if repo_dir.exists() {
                let skills = self.scan_directory(repo_dir, SkillScope::Repo)?;
                all_skills.extend(skills);
            }
        }

        // Register all skills (later entries overwrite earlier ones with same name)
        let mut registry = self.skills.write().await;
        for skill in &all_skills {
            registry.insert(skill.metadata.name.clone(), skill.clone());
        }

        Ok(all_skills)
    }

    /// Scan a single directory for skills.
    fn scan_directory(&self, dir: &Path, scope: SkillScope) -> Result<Vec<Skill>> {
        let mut skills = Vec::new();

        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();

            if path.is_dir() {
                let skill_md = path.join("SKILL.md");
                if skill_md.exists() {
                    match self.load_skill(&path, scope) {
                        Ok(skill) => skills.push(skill),
                        Err(e) => {
                            tracing::warn!("Failed to load skill from {}: {}", path.display(), e);
                        }
                    }
                }
            }
        }

        Ok(skills)
    }

    /// Load a skill from a directory.
    fn load_skill(&self, skill_dir: &Path, scope: SkillScope) -> Result<Skill> {
        let skill_md_path = skill_dir.join("SKILL.md");
        let content = std::fs::read_to_string(&skill_md_path)?;

        // Parse YAML frontmatter (includes short_description from metadata section)
        let (mut metadata, markdown) = parse_skill_md(&content)?;

        // Load optional SKILL.toml interface metadata
        metadata.interface = load_skill_interface(skill_dir);

        // Validate metadata
        metadata.validate()?;

        // Find supporting files
        let supporting_files = self.find_supporting_files(skill_dir)?;

        Ok(Skill {
            metadata,
            content: markdown,
            path: skill_dir.to_path_buf(),
            scope,
            supporting_files,
        })
    }

    /// Find supporting files in a skill directory.
    fn find_supporting_files(&self, skill_dir: &Path) -> Result<Vec<String>> {
        let mut files = Vec::new();

        for entry in std::fs::read_dir(skill_dir)? {
            let entry = entry?;
            let path = entry.path();
            let filename = path.file_name().and_then(|n| n.to_str()).unwrap_or("");

            // Skip SKILL.md and SKILL.toml
            if filename == "SKILL.md" || filename == SKILLS_TOML_FILENAME {
                continue;
            }

            // Include markdown files, scripts, and common formats
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
            if matches!(
                ext,
                "md" | "py" | "sh" | "js" | "ts" | "json" | "yaml" | "yml" | "txt"
            ) {
                if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                    files.push(name.to_string());
                }
            }

            // Include script directories
            if path.is_dir() && matches!(filename, "scripts" | "templates" | "examples" | "assets")
            {
                files.push(filename.to_string());
            }
        }

        Ok(files)
    }

    /// Get a skill by name.
    pub async fn get(&self, name: &str) -> Option<Skill> {
        self.skills.read().await.get(name).cloned()
    }

    /// List all loaded skills.
    pub async fn list(&self) -> Vec<Skill> {
        self.skills.read().await.values().cloned().collect()
    }

    /// Find skills relevant to a query based on description matching.
    pub async fn find_relevant(&self, query: &str) -> Vec<Skill> {
        let query_lower = query.to_lowercase();
        let skills = self.skills.read().await;

        skills
            .values()
            .filter(|skill| {
                let desc_lower = skill.metadata.description.to_lowercase();
                let name_lower = skill.metadata.name.to_lowercase();

                // Check if query terms appear in description or name
                query_lower
                    .split_whitespace()
                    .any(|term| desc_lower.contains(term) || name_lower.contains(term))
            })
            .cloned()
            .collect()
    }

    /// Get skills by scope.
    pub async fn get_by_scope(&self, scope: SkillScope) -> Vec<Skill> {
        self.skills
            .read()
            .await
            .values()
            .filter(|s| s.scope == scope)
            .cloned()
            .collect()
    }

    /// Get skills by source (legacy alias for get_by_scope).
    #[deprecated(since = "1.0.0", note = "Use get_by_scope instead")]
    pub async fn get_by_source(&self, scope: SkillScope) -> Vec<Skill> {
        self.get_by_scope(scope).await
    }

    /// List all skills sorted by priority (highest priority first).
    pub async fn list_by_priority(&self) -> Vec<Skill> {
        let mut skills: Vec<Skill> = self.skills.read().await.values().cloned().collect();
        skills.sort_by_key(|s| s.scope.priority());
        skills
    }

    /// Reload all skills.
    pub async fn reload(&self) -> Result<Vec<Skill>> {
        self.skills.write().await.clear();
        self.scan().await
    }
}

/// Parse a SKILL.md file into metadata and content.
fn parse_skill_md(content: &str) -> Result<(SkillMetadata, String)> {
    let content = content.trim();

    // Check for YAML frontmatter
    if !content.starts_with("---") {
        return Err(CortexError::InvalidInput(
            "SKILL.md must start with YAML frontmatter (---)".to_string(),
        ));
    }

    // Find the closing ---
    let rest = &content[3..];
    let end_idx = rest.find("\n---").ok_or_else(|| {
        CortexError::InvalidInput("Missing closing --- for YAML frontmatter".to_string())
    })?;

    let yaml_content = rest[..end_idx].trim();
    let markdown_content = rest[end_idx + 4..].trim();

    // Parse YAML frontmatter (with metadata section support)
    let frontmatter: SkillFrontmatter = serde_yaml::from_str(yaml_content)
        .map_err(|e| CortexError::InvalidInput(format!("Invalid YAML frontmatter: {e}")))?;

    // Extract short_description from metadata section and sanitize
    let short_description = frontmatter
        .metadata
        .short_description
        .as_deref()
        .map(sanitize_single_line)
        .filter(|value| !value.is_empty());

    // Build SkillMetadata
    let metadata = SkillMetadata {
        name: sanitize_single_line(&frontmatter.name),
        description: sanitize_single_line(&frontmatter.description),
        short_description,
        allowed_tools: frontmatter.allowed_tools,
        version: frontmatter.version,
        author: frontmatter.author,
        tags: frontmatter.tags,
        interface: None, // Will be populated by load_skill_interface
    };

    Ok((metadata, markdown_content.to_string()))
}

/// Load skill interface metadata from an optional SKILL.toml file.
///
/// This function fails open: if SKILL.toml is missing or invalid, it returns None
/// without preventing the skill from loading.
fn load_skill_interface(skill_dir: &Path) -> Option<SkillInterface> {
    let interface_path = skill_dir.join(SKILLS_TOML_FILENAME);
    if !interface_path.exists() {
        return None;
    }

    let contents = match std::fs::read_to_string(&interface_path) {
        Ok(contents) => contents,
        Err(error) => {
            tracing::warn!(
                "ignoring {path}: failed to read SKILL.toml: {error}",
                path = interface_path.display()
            );
            return None;
        }
    };

    let parsed: SkillToml = match toml::from_str(&contents) {
        Ok(parsed) => parsed,
        Err(error) => {
            tracing::warn!(
                "ignoring {path}: invalid TOML: {error}",
                path = interface_path.display()
            );
            return None;
        }
    };

    let interface = parsed.interface?;

    let skill_interface = SkillInterface {
        display_name: resolve_str(
            interface.display_name,
            MAX_NAME_LEN,
            "interface.display_name",
        ),
        short_description: resolve_str(
            interface.short_description,
            MAX_SHORT_DESCRIPTION_LEN,
            "interface.short_description",
        ),
        icon_small: resolve_asset_path(skill_dir, "interface.icon_small", interface.icon_small),
        icon_large: resolve_asset_path(skill_dir, "interface.icon_large", interface.icon_large),
        brand_color: resolve_color_str(interface.brand_color, "interface.brand_color"),
        default_prompt: resolve_str(
            interface.default_prompt,
            MAX_DEFAULT_PROMPT_LEN,
            "interface.default_prompt",
        ),
    };

    if skill_interface.has_fields() {
        Some(skill_interface)
    } else {
        None
    }
}

/// Resolve and validate an asset path from SKILL.toml.
///
/// Icons must be relative paths under the skill's assets/ directory.
fn resolve_asset_path(
    skill_dir: &Path,
    field: &'static str,
    path: Option<PathBuf>,
) -> Option<PathBuf> {
    let path = path?;
    if path.as_os_str().is_empty() {
        return None;
    }

    if path.is_absolute() {
        tracing::warn!("ignoring {field}: icon must be a relative assets path");
        return None;
    }

    // Normalize the path and ensure it's under assets/
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::Normal(component) => normalized.push(component),
            Component::ParentDir => {
                tracing::warn!("ignoring {field}: icon path must not contain '..'");
                return None;
            }
            _ => {
                tracing::warn!("ignoring {field}: icon path must be under assets/");
                return None;
            }
        }
    }

    // Verify path starts with "assets/"
    let mut components = normalized.components();
    match components.next() {
        Some(Component::Normal(component)) if component == "assets" => {}
        _ => {
            tracing::warn!("ignoring {field}: icon path must be under assets/");
            return None;
        }
    }

    Some(skill_dir.join(normalized))
}

/// Sanitize a string by collapsing whitespace into single spaces.
fn sanitize_single_line(raw: &str) -> String {
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Resolve and validate a string field from SKILL.toml.
fn resolve_str(value: Option<String>, max_len: usize, field: &'static str) -> Option<String> {
    let value = value?;
    let value = sanitize_single_line(&value);
    if value.is_empty() {
        tracing::warn!("ignoring {field}: value is empty");
        return None;
    }
    if value.chars().count() > max_len {
        tracing::warn!("ignoring {field}: exceeds maximum length of {max_len} characters");
        return None;
    }
    Some(value)
}

/// Resolve and validate a color string (#RRGGBB format) from SKILL.toml.
fn resolve_color_str(value: Option<String>, field: &'static str) -> Option<String> {
    let value = value?;
    let value = value.trim();
    if value.is_empty() {
        tracing::warn!("ignoring {field}: value is empty");
        return None;
    }
    let mut chars = value.chars();
    if value.len() == 7 && chars.next() == Some('#') && chars.all(|c| c.is_ascii_hexdigit()) {
        Some(value.to_string())
    } else {
        tracing::warn!("ignoring {field}: expected #RRGGBB, got {value}");
        None
    }
}

/// Builder for creating skills programmatically.
pub struct SkillBuilder {
    metadata: SkillMetadata,
    content: String,
    path: PathBuf,
    scope: SkillScope,
}

impl SkillBuilder {
    /// Create a new skill builder.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            metadata: SkillMetadata {
                name: name.into(),
                description: String::new(),
                short_description: None,
                allowed_tools: None,
                version: None,
                author: None,
                tags: Vec::new(),
                interface: None,
            },
            content: String::new(),
            path: PathBuf::new(),
            scope: SkillScope::User,
        }
    }

    /// Set the description.
    pub fn description(mut self, desc: impl Into<String>) -> Self {
        self.metadata.description = desc.into();
        self
    }

    /// Set the short description.
    pub fn short_description(mut self, desc: impl Into<String>) -> Self {
        self.metadata.short_description = Some(desc.into());
        self
    }

    /// Set allowed tools.
    pub fn allowed_tools(mut self, tools: Vec<String>) -> Self {
        self.metadata.allowed_tools = Some(tools);
        self
    }

    /// Set the content.
    pub fn content(mut self, content: impl Into<String>) -> Self {
        self.content = content.into();
        self
    }

    /// Set the scope.
    pub fn scope(mut self, scope: SkillScope) -> Self {
        self.scope = scope;
        self
    }

    /// Set the source (legacy alias for scope).
    #[deprecated(since = "1.0.0", note = "Use scope instead")]
    pub fn source(mut self, scope: SkillScope) -> Self {
        self.scope = scope;
        self
    }

    /// Set the path.
    pub fn path(mut self, path: impl Into<PathBuf>) -> Self {
        self.path = path.into();
        self
    }

    /// Set version.
    pub fn version(mut self, version: impl Into<String>) -> Self {
        self.metadata.version = Some(version.into());
        self
    }

    /// Add a tag.
    pub fn tag(mut self, tag: impl Into<String>) -> Self {
        self.metadata.tags.push(tag.into());
        self
    }

    /// Set the interface metadata.
    pub fn interface(mut self, interface: SkillInterface) -> Self {
        self.metadata.interface = Some(interface);
        self
    }

    /// Build the skill.
    pub fn build(self) -> Result<Skill> {
        self.metadata.validate()?;

        Ok(Skill {
            metadata: self.metadata,
            content: self.content,
            path: self.path,
            scope: self.scope,
            supporting_files: Vec::new(),
        })
    }
}

/// Generate the SKILL.md content for a skill.
pub fn generate_skill_md(skill: &Skill) -> String {
    let mut yaml = String::from("---\n");
    yaml.push_str(&format!("name: {}\n", skill.metadata.name));
    yaml.push_str(&format!("description: {}\n", skill.metadata.description));

    if let Some(ref short_desc) = skill.metadata.short_description {
        yaml.push_str("metadata:\n");
        yaml.push_str(&format!("  short-description: {short_desc}\n"));
    }

    if let Some(ref tools) = skill.metadata.allowed_tools {
        yaml.push_str(&format!("allowed-tools: {}\n", tools.join(", ")));
    }

    if let Some(ref version) = skill.metadata.version {
        yaml.push_str(&format!("version: {version}\n"));
    }

    if let Some(ref author) = skill.metadata.author {
        yaml.push_str(&format!("author: {author}\n"));
    }

    if !skill.metadata.tags.is_empty() {
        yaml.push_str(&format!("tags: [{}]\n", skill.metadata.tags.join(", ")));
    }

    yaml.push_str("---\n\n");
    yaml.push_str(&skill.content);

    yaml
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_skill_md() {
        let content = r#"---
name: test-skill
description: A test skill for unit testing
allowed-tools: [Read, Grep, Glob]
---

# Test Skill

## Instructions
This is a test skill.
"#;

        let (metadata, markdown) = parse_skill_md(content).unwrap();

        assert_eq!(metadata.name, "test-skill");
        assert_eq!(metadata.description, "A test skill for unit testing");
        assert_eq!(
            metadata.allowed_tools,
            Some(vec![
                "Read".to_string(),
                "Grep".to_string(),
                "Glob".to_string()
            ])
        );
        assert!(markdown.contains("# Test Skill"));
    }

    #[test]
    fn test_parse_skill_md_with_short_description() {
        let content = r#"---
name: test-skill
description: A long description for the skill
metadata:
  short-description: Short summary
---

# Test Skill
"#;

        let (metadata, _) = parse_skill_md(content).unwrap();

        assert_eq!(metadata.name, "test-skill");
        assert_eq!(metadata.description, "A long description for the skill");
        assert_eq!(
            metadata.short_description,
            Some("Short summary".to_string())
        );
    }

    #[test]
    fn test_skill_metadata_validation() {
        // Valid name
        let meta = SkillMetadata {
            name: "valid-skill-123".to_string(),
            description: "Test".to_string(),
            short_description: None,
            allowed_tools: None,
            version: None,
            author: None,
            tags: Vec::new(),
            interface: None,
        };
        assert!(meta.validate().is_ok());

        // Invalid name (uppercase)
        let meta = SkillMetadata {
            name: "Invalid-Skill".to_string(),
            description: "Test".to_string(),
            short_description: None,
            allowed_tools: None,
            version: None,
            author: None,
            tags: Vec::new(),
            interface: None,
        };
        assert!(meta.validate().is_err());

        // Invalid name (too long)
        let meta = SkillMetadata {
            name: "a".repeat(65),
            description: "Test".to_string(),
            short_description: None,
            allowed_tools: None,
            version: None,
            author: None,
            tags: Vec::new(),
            interface: None,
        };
        assert!(meta.validate().is_err());
    }

    #[test]
    fn test_skill_builder() {
        let skill = SkillBuilder::new("my-skill")
            .description("A custom skill")
            .short_description("Short desc")
            .allowed_tools(vec!["Read".to_string()])
            .content("# Instructions\nDo something")
            .version("1.0.0")
            .tag("testing")
            .build()
            .unwrap();

        assert_eq!(skill.id(), "my-skill");
        assert_eq!(
            skill.metadata.short_description,
            Some("Short desc".to_string())
        );
        assert!(skill.allows_tool("Read"));
        assert!(!skill.allows_tool("Execute"));
    }

    #[test]
    fn test_skill_builder_with_interface() {
        let interface = SkillInterface {
            display_name: Some("My Skill".to_string()),
            short_description: Some("Interface short desc".to_string()),
            icon_small: None,
            icon_large: None,
            brand_color: Some("#3B82F6".to_string()),
            default_prompt: Some("Do the thing".to_string()),
        };

        let skill = SkillBuilder::new("my-skill")
            .description("A custom skill")
            .interface(interface)
            .build()
            .unwrap();

        assert_eq!(skill.display_name(), "My Skill");
        assert_eq!(skill.short_description(), Some("Interface short desc"));
    }

    #[test]
    fn test_skill_allows_tool() {
        let skill = SkillBuilder::new("restricted")
            .description("Restricted skill")
            .allowed_tools(vec!["Read".to_string(), "Grep".to_string()])
            .build()
            .unwrap();

        assert!(skill.allows_tool("Read"));
        assert!(skill.allows_tool("Grep"));
        assert!(!skill.allows_tool("Execute"));
        assert!(!skill.allows_tool("Write"));

        // Skill without restrictions
        let unrestricted = SkillBuilder::new("unrestricted")
            .description("No restrictions")
            .build()
            .unwrap();

        assert!(unrestricted.allows_tool("Execute"));
        assert!(unrestricted.allows_tool("Write"));
    }

    #[test]
    fn test_skill_interface_has_fields() {
        let empty = SkillInterface::default();
        assert!(!empty.has_fields());

        let with_name = SkillInterface {
            display_name: Some("Test".to_string()),
            ..Default::default()
        };
        assert!(with_name.has_fields());

        let with_color = SkillInterface {
            brand_color: Some("#FF0000".to_string()),
            ..Default::default()
        };
        assert!(with_color.has_fields());
    }

    #[test]
    fn test_sanitize_single_line() {
        assert_eq!(sanitize_single_line("hello  world"), "hello world");
        assert_eq!(sanitize_single_line("  leading"), "leading");
        assert_eq!(sanitize_single_line("trailing  "), "trailing");
        assert_eq!(sanitize_single_line("multiple\n\nlines"), "multiple lines");
    }

    #[test]
    fn test_resolve_color_str() {
        assert_eq!(
            resolve_color_str(Some("#3B82F6".to_string()), "test"),
            Some("#3B82F6".to_string())
        );
        assert_eq!(resolve_color_str(Some("blue".to_string()), "test"), None);
        assert_eq!(resolve_color_str(Some("#GGG".to_string()), "test"), None);
        assert_eq!(resolve_color_str(Some("".to_string()), "test"), None);
        assert_eq!(resolve_color_str(None, "test"), None);
    }

    #[test]
    fn test_skill_scope_priority() {
        assert!(SkillScope::Repo.priority() < SkillScope::User.priority());
        assert!(SkillScope::User.priority() < SkillScope::System.priority());
        assert!(SkillScope::System.priority() < SkillScope::Admin.priority());
    }

    #[test]
    fn test_generate_skill_md_with_short_description() {
        let skill = SkillBuilder::new("test-skill")
            .description("Long description")
            .short_description("Short summary")
            .content("# Instructions")
            .build()
            .unwrap();

        let md = generate_skill_md(&skill);
        assert!(md.contains("name: test-skill"));
        assert!(md.contains("description: Long description"));
        assert!(md.contains("metadata:"));
        assert!(md.contains("short-description: Short summary"));
    }
}
