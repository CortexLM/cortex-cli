# AGENT_4: Custom Slash Commands & Droids

## Mission

Implémenter un système complet de commandes personnalisées et de droids (subagents réutilisables) définis en Markdown, inspiré de Droid (Factory.ai) et Claude Code.

## Contexte

**Source de référence:** AMELIORATIONS.md Sections 3.2, 3.3, 8.2.5  
**Priorité:** 🔴 Critique  
**Effort estimé:** 4-5 jours développeur  
**Dépendances internes:** cortex-commands/ (existant), cortex-agents/

## État Actuel dans cortex-cli

Le crate `cortex-commands/` existe avec:
- ✅ Chargement de commandes depuis fichiers .md
- ✅ YAML frontmatter
- ✅ Substitution de variables ($ARGUMENTS, $1, $2)
- ✅ Commande /init builtin
- ❌ Commandes de gestion TUI (/commands, /droids)
- ❌ Import depuis .claude/ ou .agents/
- ❌ Catégories d'outils pour droids
- ❌ reasoningEffort configuration

## Objectifs Spécifiques

### 1. Gestionnaire de Commandes TUI

Créer `cortex-commands/src/manager.rs`:

```rust
use std::path::PathBuf;
use tokio::sync::mpsc;

/// État du gestionnaire de commandes dans le TUI
pub struct CommandManager {
    /// Commandes chargées
    commands: Vec<Command>,
    /// Chemin projet courant
    project_path: Option<PathBuf>,
    /// Canal pour notifications de reload
    reload_tx: mpsc::Sender<()>,
}

impl CommandManager {
    pub fn new() -> Self {
        Self {
            commands: Vec::new(),
            project_path: None,
            reload_tx: mpsc::channel(1).0,
        }
    }
    
    /// Charge les commandes depuis tous les chemins
    pub async fn load_all(&mut self) -> Result<usize, LoaderError> {
        let mut loader = CommandLoader::new();
        
        // 1. Commandes globales (~/.config/cortex/commands/)
        if let Some(config_dir) = dirs::config_dir() {
            let global_path = config_dir.join("cortex/commands");
            loader.add_path(&global_path);
        }
        
        // 2. Commandes projet (.cortex/commands/)
        if let Some(ref project) = self.project_path {
            loader.add_path(&project.join(".cortex/commands"));
        }
        
        self.commands = loader.load_all().await?;
        Ok(self.commands.len())
    }
    
    /// Recharge les commandes (hotkey R)
    pub async fn reload(&mut self) -> Result<usize, LoaderError> {
        self.load_all().await
    }
    
    /// Importe depuis un répertoire externe (.claude/, .agents/)
    pub async fn import_from(&mut self, source_dir: &Path) -> Result<usize, LoaderError> {
        let imported = self.scan_and_convert(source_dir).await?;
        
        // Copier vers le répertoire cible
        let target = self.project_path
            .as_ref()
            .map(|p| p.join(".cortex/commands"))
            .unwrap_or_else(|| {
                dirs::config_dir()
                    .unwrap()
                    .join("cortex/commands")
            });
        
        for cmd in &imported {
            let dest = target.join(format!("{}.md", cmd.name()));
            cmd.save_to(&dest)?;
        }
        
        self.reload().await
    }
    
    /// Scanne et convertit les commandes d'autres formats
    async fn scan_and_convert(&self, dir: &Path) -> Result<Vec<Command>, LoaderError> {
        let mut commands = Vec::new();
        
        // Scan récursif
        for entry in walkdir::WalkDir::new(dir)
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.path().extension().map_or(false, |ext| ext == "md"))
        {
            if let Ok(cmd) = self.convert_external_command(entry.path()).await {
                commands.push(cmd);
            }
        }
        
        Ok(commands)
    }
    
    /// Convertit une commande Claude Code vers le format Cortex
    async fn convert_external_command(&self, path: &Path) -> Result<Command, LoaderError> {
        let content = tokio::fs::read_to_string(path).await?;
        
        // Parser le frontmatter YAML
        let (frontmatter, body) = parse_frontmatter(&content)?;
        
        // Mapper les champs Claude Code → Cortex
        let config = CommandConfig {
            description: frontmatter.get("description")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string(),
            agent: frontmatter.get("agent")
                .and_then(|v| v.as_str())
                .map(String::from),
            model: frontmatter.get("model")
                .and_then(|v| v.as_str())
                .map(String::from),
            subtask: frontmatter.get("subtask")
                .and_then(|v| v.as_bool())
                .unwrap_or(false),
            tools: frontmatter.get("tools")
                .and_then(|v| v.as_sequence())
                .map(|seq| seq.iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect()),
            ..Default::default()
        };
        
        Ok(Command::new(
            path.file_stem().unwrap().to_string_lossy().to_string(),
            config,
            body,
        ))
    }
    
    /// Liste les commandes disponibles
    pub fn list(&self) -> &[Command] {
        &self.commands
    }
    
    /// Trouve une commande par nom
    pub fn find(&self, name: &str) -> Option<&Command> {
        self.commands.iter().find(|c| c.name() == name)
    }
}
```

### 2. Système de Droids (Subagents Réutilisables)

Créer `cortex-agents/src/droid/`:

```rust
// droid/mod.rs
pub mod config;
pub mod loader;
pub mod registry;

// droid/config.rs
use serde::{Deserialize, Serialize};

/// Configuration d'un Droid
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DroidConfig {
    /// Nom unique du droid
    pub name: String,
    /// Description pour l'affichage
    pub description: String,
    /// Modèle à utiliser (ou "inherit" pour celui de la session)
    #[serde(default = "default_model")]
    pub model: String,
    /// Effort de raisonnement (low, medium, high)
    #[serde(default)]
    pub reasoning_effort: ReasoningEffort,
    /// Outils autorisés (liste ou catégorie)
    #[serde(default)]
    pub tools: ToolsConfig,
    /// Prompt système du droid
    #[serde(skip)]
    pub prompt: String,
}

fn default_model() -> String {
    "inherit".to_string()
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReasoningEffort {
    Low,
    #[default]
    Medium,
    High,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ToolsConfig {
    /// Liste explicite d'outils
    List(Vec<String>),
    /// Catégorie prédéfinie
    Category(ToolCategory),
}

impl Default for ToolsConfig {
    fn default() -> Self {
        ToolsConfig::Category(ToolCategory::ReadOnly)
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToolCategory {
    /// Read, LS, Grep, Glob
    ReadOnly,
    /// Create, Edit, ApplyPatch
    Edit,
    /// Execute
    Execute,
    /// WebSearch, FetchUrl
    Web,
    /// Outils MCP dynamiques
    Mcp,
    /// Tous les outils
    All,
}

impl ToolCategory {
    pub fn tools(&self) -> Vec<&'static str> {
        match self {
            ToolCategory::ReadOnly => vec!["Read", "LS", "Grep", "Glob"],
            ToolCategory::Edit => vec!["Create", "Edit", "ApplyPatch"],
            ToolCategory::Execute => vec!["Execute"],
            ToolCategory::Web => vec!["WebSearch", "FetchUrl"],
            ToolCategory::Mcp => vec![], // Dynamique
            ToolCategory::All => vec![
                "Read", "LS", "Grep", "Glob",
                "Create", "Edit", "ApplyPatch",
                "Execute", "WebSearch", "FetchUrl",
            ],
        }
    }
}

impl ToolsConfig {
    pub fn allowed_tools(&self) -> Vec<String> {
        match self {
            ToolsConfig::List(tools) => tools.clone(),
            ToolsConfig::Category(cat) => cat.tools().iter()
                .map(|s| s.to_string())
                .collect(),
        }
    }
}
```

### 3. Loader de Droids

```rust
// droid/loader.rs
use std::path::Path;

pub struct DroidLoader {
    search_paths: Vec<PathBuf>,
}

impl DroidLoader {
    pub fn new() -> Self {
        Self { search_paths: Vec::new() }
    }
    
    pub fn with_default_paths(mut self, project_root: Option<&Path>) -> Self {
        // 1. Personnel (~/.config/cortex/droids/)
        if let Some(config) = dirs::config_dir() {
            self.search_paths.push(config.join("cortex/droids"));
        }
        
        // 2. Projet (.cortex/droids/)
        if let Some(root) = project_root {
            self.search_paths.push(root.join(".cortex/droids"));
        }
        
        self
    }
    
    /// Charge tous les droids
    pub async fn load_all(&self) -> Result<Vec<DroidConfig>, DroidError> {
        let mut droids = Vec::new();
        
        for path in &self.search_paths {
            if path.exists() {
                self.load_from_dir(path, &mut droids).await?;
            }
        }
        
        Ok(droids)
    }
    
    async fn load_from_dir(
        &self, 
        dir: &Path, 
        droids: &mut Vec<DroidConfig>
    ) -> Result<(), DroidError> {
        let mut entries = tokio::fs::read_dir(dir).await?;
        
        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();
            if path.extension().map_or(false, |e| e == "md") {
                match self.load_droid(&path).await {
                    Ok(droid) => droids.push(droid),
                    Err(e) => tracing::warn!("Failed to load droid {:?}: {}", path, e),
                }
            }
        }
        
        Ok(())
    }
    
    async fn load_droid(&self, path: &Path) -> Result<DroidConfig, DroidError> {
        let content = tokio::fs::read_to_string(path).await?;
        
        // Parser frontmatter YAML
        let (frontmatter, body) = parse_frontmatter(&content)?;
        
        let mut config: DroidConfig = serde_yaml::from_value(frontmatter)?;
        config.prompt = body;
        
        // Valider le nom
        if config.name.is_empty() {
            config.name = path.file_stem()
                .unwrap()
                .to_string_lossy()
                .to_string();
        }
        
        Ok(config)
    }
}

fn parse_frontmatter(content: &str) -> Result<(serde_yaml::Value, String), DroidError> {
    let content = content.trim();
    
    if !content.starts_with("---") {
        return Ok((serde_yaml::Value::Mapping(Default::default()), content.to_string()));
    }
    
    let end = content[3..].find("---")
        .ok_or(DroidError::InvalidFrontmatter)?;
    
    let yaml_str = &content[3..end + 3];
    let body = content[end + 6..].trim();
    
    let frontmatter: serde_yaml::Value = serde_yaml::from_str(yaml_str)?;
    
    Ok((frontmatter, body.to_string()))
}
```

### 4. Registry de Droids

```rust
// droid/registry.rs

pub struct DroidRegistry {
    droids: HashMap<String, DroidConfig>,
}

impl DroidRegistry {
    pub fn new() -> Self {
        Self { droids: HashMap::new() }
    }
    
    pub fn register(&mut self, droid: DroidConfig) {
        self.droids.insert(droid.name.clone(), droid);
    }
    
    pub fn get(&self, name: &str) -> Option<&DroidConfig> {
        self.droids.get(name)
    }
    
    pub fn list(&self) -> impl Iterator<Item = &DroidConfig> {
        self.droids.values()
    }
    
    /// Convertit un droid en AgentInfo pour utilisation
    pub fn to_agent_info(&self, name: &str) -> Option<AgentInfo> {
        self.get(name).map(|droid| {
            let mut info = AgentInfo::new(&droid.name)
                .with_description(&droid.description)
                .with_prompt(&droid.prompt);
            
            // Modèle
            if droid.model != "inherit" {
                info = info.with_model(&droid.model);
            }
            
            // Outils
            for tool in droid.tools.allowed_tools() {
                info = info.enable_tool(tool);
            }
            
            info
        })
    }
}
```

### 5. Commandes TUI Built-in

Ajouter dans `cortex-commands/src/builtin/`:

```rust
// builtin/commands_cmd.rs
/// /commands - Ouvre le gestionnaire de commandes
pub struct CommandsCommand;

impl CommandsCommand {
    pub fn execute(&self, ui: &mut TuiState) -> Result<()> {
        ui.show_commands_manager();
        Ok(())
    }
}

// builtin/droids_cmd.rs  
/// /droids - Ouvre le gestionnaire de droids
pub struct DroidsCommand;

impl DroidsCommand {
    pub fn execute(&self, ui: &mut TuiState) -> Result<()> {
        ui.show_droids_manager();
        Ok(())
    }
}
```

### 6. Import depuis Claude Code

```rust
// cortex-commands/src/import.rs

/// Importe les commandes et agents depuis .claude/
pub struct ClaudeImporter {
    source_dirs: Vec<PathBuf>,
}

impl ClaudeImporter {
    pub fn new() -> Self {
        let mut dirs = Vec::new();
        
        // ~/.claude/commands/
        if let Some(home) = dirs::home_dir() {
            dirs.push(home.join(".claude/commands"));
            dirs.push(home.join(".claude/agents"));
        }
        
        Self { source_dirs: dirs }
    }
    
    /// Scan pour commandes et agents à importer
    pub fn scan(&self) -> ImportScan {
        let mut scan = ImportScan::new();
        
        for dir in &self.source_dirs {
            if dir.exists() {
                if let Ok(entries) = std::fs::read_dir(dir) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if path.extension().map_or(false, |e| e == "md") {
                            if dir.ends_with("agents") {
                                scan.agents.push(path);
                            } else {
                                scan.commands.push(path);
                            }
                        }
                    }
                }
            }
        }
        
        scan
    }
    
    /// Importe les éléments sélectionnés
    pub async fn import(
        &self, 
        items: &[PathBuf], 
        target: &Path,
        as_type: ImportType,
    ) -> Result<usize, ImportError> {
        let mut count = 0;
        
        for path in items {
            let content = tokio::fs::read_to_string(path).await?;
            let converted = self.convert(&content, as_type)?;
            
            let dest = target.join(
                path.file_name().unwrap()
            );
            tokio::fs::write(&dest, converted).await?;
            count += 1;
        }
        
        Ok(count)
    }
    
    fn convert(&self, content: &str, as_type: ImportType) -> Result<String, ImportError> {
        // Conversion du format Claude Code vers Cortex
        // ... mapping des champs ...
        Ok(content.to_string())
    }
}

#[derive(Debug)]
pub struct ImportScan {
    pub commands: Vec<PathBuf>,
    pub agents: Vec<PathBuf>,
}

impl ImportScan {
    pub fn new() -> Self {
        Self { commands: Vec::new(), agents: Vec::new() }
    }
    
    pub fn total(&self) -> usize {
        self.commands.len() + self.agents.len()
    }
}

#[derive(Debug, Clone, Copy)]
pub enum ImportType {
    Command,
    Droid,
}
```

## Fichiers à Créer

```
cortex-commands/src/
├── manager.rs
├── import.rs
├── builtin/
│   ├── commands_cmd.rs
│   └── droids_cmd.rs

cortex-agents/src/
├── droid/
│   ├── mod.rs
│   ├── config.rs
│   ├── loader.rs
│   └── registry.rs
```

## Fichiers à Modifier

1. `cortex-commands/src/lib.rs` - Exports
2. `cortex-commands/src/builtin/mod.rs` - Ajouter commandes
3. `cortex-agents/src/lib.rs` - Exports droids
4. `cortex-tui/src/app.rs` - Intégrer managers

## Format de Fichier Droid

```markdown
---
name: code-reviewer
description: Reviews diffs for correctness and security risks
model: inherit
reasoningEffort: high
tools: read-only  # ou ["Read", "Grep", "Glob"]
---

You are the team's senior code reviewer. Focus on:

1. Security vulnerabilities
2. Performance issues
3. Code style consistency
4. Edge cases not handled

Be constructive but thorough. Prioritize issues by severity:
- [P0] Critical - blocks release
- [P1] High - fix before merge
- [P2] Medium - should fix eventually
- [P3] Low - nice to have
```

## Tests Requis

```rust
#[cfg(test)]
mod tests {
    #[test]
    fn test_droid_config_parsing() {
        let yaml = r#"
name: test-droid
description: Test droid
model: claude-3.5
tools: read-only
"#;
        let config: DroidConfig = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(config.name, "test-droid");
        assert!(matches!(config.tools, ToolsConfig::Category(ToolCategory::ReadOnly)));
    }
    
    #[test]
    fn test_tool_category_expansion() {
        let cat = ToolCategory::ReadOnly;
        let tools = cat.tools();
        assert!(tools.contains(&"Read"));
        assert!(!tools.contains(&"Execute"));
    }
    
    #[tokio::test]
    async fn test_claude_import_scan() {
        // Setup test fixtures
        // ...
    }
    
    #[test]
    fn test_command_variable_substitution() {
        let template = "Review branch $1 against $2";
        let result = substitute_placeholders(template, &["feature", "main"]);
        assert_eq!(result, "Review branch feature against main");
    }
}
```

## Sécurité

1. **Validation des paths** - Empêcher path traversal dans les imports
2. **Sandbox des commandes** - Commandes exécutables dans un sandbox
3. **Limite de taille** - Fichiers de commandes limités (ex: 100KB)
4. **Pas d'exécution auto** - Les commandes importées nécessitent review

## Ce Qu'il Ne Faut PAS Faire

1. ❌ Exécuter automatiquement les commandes importées
2. ❌ Permettre l'accès au système de fichiers hors workspace
3. ❌ Ignorer les erreurs de parsing (fail silencieux)
4. ❌ Charger des fichiers non-.md comme commandes
5. ❌ Permettre l'injection via variables non-échappées

## Critères de Succès

- [ ] /commands ouvre le gestionnaire
- [ ] /droids ouvre le gestionnaire
- [ ] Import depuis .claude/ fonctionne
- [ ] Catégories d'outils (read-only, edit, etc.) fonctionnent
- [ ] reasoningEffort est respecté
- [ ] Tests passent
- [ ] Documentation complète

## Estimation

| Tâche | Durée |
|-------|-------|
| CommandManager | 1 jour |
| DroidConfig + Loader | 1 jour |
| DroidRegistry | 0.5 jour |
| Commandes TUI | 0.5 jour |
| Import Claude Code | 1 jour |
| Tests | 1 jour |
| **Total** | **5 jours** |

---

*Agent autonome - Pas de dépendance externe*
