# AGENT_9: Skills System Complet

## Mission

Implémenter un système de skills complet avec isolation de contexte, hot reloading, et support de métadonnées SKILL.toml.

## Contexte

**Priorité:** 🟠 Important  
**Effort estimé:** 5-6 jours développeur  
**Présent dans:** Claude Code, Codex

## État Actuel dans cortex-cli

### Ce qui existe déjà ✅

- `cortex-plugins/` - Système de plugins basique
- `cortex-commands/` - Custom commands

### Ce qui manque ❌

- Skills avec contexte isolé
- Hot reloading sans redémarrage
- SKILL.toml metadata
- Wildcard pattern matching
- Skills auto-allowed

## Objectifs Spécifiques

### 1. Skill Definition

```rust
// cortex-skills/src/skill.rs

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Skill {
    pub id: String,
    pub name: String,
    pub description: String,
    pub version: String,
    pub prompt: String,
    pub config: SkillConfig,
    pub metadata: SkillMetadata,
    pub loaded_at: Instant,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillConfig {
    /// Modèle spécifique pour cette skill (optionnel)
    pub model: Option<String>,
    /// Outils autorisés
    pub allowed_tools: Vec<String>,
    /// Outils interdits
    pub denied_tools: Vec<String>,
    /// Auto-allowed sans permission
    pub auto_allowed: bool,
    /// Effort de raisonnement
    pub reasoning_effort: Option<ReasoningEffort>,
    /// Timeout en secondes
    pub timeout: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillMetadata {
    pub author: Option<String>,
    pub icon: Option<String>,
    pub tags: Vec<String>,
    pub homepage: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum ReasoningEffort {
    Low,
    Medium,
    High,
}
```

### 2. SKILL.toml Parser

```rust
// cortex-skills/src/parser.rs

use toml;

/// Parse un fichier SKILL.toml
pub fn parse_skill_toml(path: &Path) -> Result<Skill> {
    let content = fs::read_to_string(path)?;
    let toml: SkillToml = toml::from_str(&content)?;
    
    // Charger le prompt depuis skill.md
    let prompt_path = path.parent().unwrap().join("skill.md");
    let prompt = if prompt_path.exists() {
        fs::read_to_string(&prompt_path)?
    } else {
        toml.prompt.clone().unwrap_or_default()
    };
    
    Ok(Skill {
        id: toml.name.clone(),
        name: toml.name,
        description: toml.description,
        version: toml.version.unwrap_or_else(|| "0.1.0".into()),
        prompt,
        config: SkillConfig {
            model: toml.model,
            allowed_tools: toml.allowed_tools.unwrap_or_default(),
            denied_tools: toml.denied_tools.unwrap_or_default(),
            auto_allowed: toml.auto_allowed.unwrap_or(false),
            reasoning_effort: toml.reasoning_effort,
            timeout: toml.timeout,
        },
        metadata: SkillMetadata {
            author: toml.author,
            icon: toml.icon,
            tags: toml.tags.unwrap_or_default(),
            homepage: toml.homepage,
        },
        loaded_at: Instant::now(),
    })
}

#[derive(Debug, Deserialize)]
struct SkillToml {
    name: String,
    description: String,
    version: Option<String>,
    prompt: Option<String>,
    model: Option<String>,
    allowed_tools: Option<Vec<String>>,
    denied_tools: Option<Vec<String>>,
    auto_allowed: Option<bool>,
    reasoning_effort: Option<ReasoningEffort>,
    timeout: Option<u64>,
    author: Option<String>,
    icon: Option<String>,
    tags: Option<Vec<String>>,
    homepage: Option<String>,
}
```

### 3. Skill Manager avec Hot Reloading

```rust
// cortex-skills/src/manager.rs

use notify::{Watcher, RecursiveMode, watcher};
use tokio::sync::RwLock;

pub struct SkillManager {
    skills: Arc<RwLock<HashMap<String, Skill>>>,
    skill_dirs: Vec<PathBuf>,
    watcher: Option<notify::RecommendedWatcher>,
}

impl SkillManager {
    pub fn new(skill_dirs: Vec<PathBuf>) -> Self {
        Self {
            skills: Arc::new(RwLock::new(HashMap::new())),
            skill_dirs,
            watcher: None,
        }
    }
    
    /// Charge toutes les skills depuis les répertoires configurés
    pub async fn load_all(&mut self) -> Result<()> {
        let mut skills = HashMap::new();
        
        for dir in &self.skill_dirs {
            if !dir.exists() {
                continue;
            }
            
            for entry in fs::read_dir(dir)? {
                let entry = entry?;
                let skill_toml = entry.path().join("SKILL.toml");
                
                if skill_toml.exists() {
                    match parse_skill_toml(&skill_toml) {
                        Ok(skill) => {
                            skills.insert(skill.id.clone(), skill);
                        }
                        Err(e) => {
                            tracing::warn!("Failed to load skill {:?}: {}", entry.path(), e);
                        }
                    }
                }
            }
        }
        
        *self.skills.write().await = skills;
        Ok(())
    }
    
    /// Active le hot reloading
    pub fn enable_hot_reload(&mut self) -> Result<()> {
        let skills = self.skills.clone();
        let skill_dirs = self.skill_dirs.clone();
        
        let (tx, rx) = std::sync::mpsc::channel();
        let mut watcher = watcher(tx, Duration::from_secs(2))?;
        
        for dir in &self.skill_dirs {
            watcher.watch(dir, RecursiveMode::Recursive)?;
        }
        
        // Spawn handler thread
        tokio::spawn(async move {
            for event in rx {
                if let Ok(event) = event {
                    match event.kind {
                        notify::EventKind::Modify(_) | notify::EventKind::Create(_) => {
                            // Recharger les skills
                            let mut manager = SkillManager::new(skill_dirs.clone());
                            if let Ok(()) = manager.load_all().await {
                                *skills.write().await = manager.skills.read().await.clone();
                                tracing::info!("Skills reloaded");
                            }
                        }
                        _ => {}
                    }
                }
            }
        });
        
        self.watcher = Some(watcher);
        Ok(())
    }
    
    /// Récupère une skill par ID
    pub async fn get(&self, id: &str) -> Option<Skill> {
        self.skills.read().await.get(id).cloned()
    }
    
    /// Liste toutes les skills
    pub async fn list(&self) -> Vec<Skill> {
        self.skills.read().await.values().cloned().collect()
    }
    
    /// Recherche avec wildcard patterns
    pub async fn match_pattern(&self, pattern: &str) -> Vec<Skill> {
        let skills = self.skills.read().await;
        
        if pattern == "*" {
            return skills.values().cloned().collect();
        }
        
        let glob = glob::Pattern::new(pattern).ok();
        
        skills.values()
            .filter(|s| {
                glob.as_ref()
                    .map(|g| g.matches(&s.id))
                    .unwrap_or(false)
            })
            .cloned()
            .collect()
    }
}
```

### 4. Skill Context Isolation

```rust
// cortex-skills/src/context.rs

pub struct SkillContext {
    pub skill: Skill,
    pub messages: Vec<Message>,
    pub tool_results: HashMap<String, serde_json::Value>,
    started_at: Instant,
}

impl SkillContext {
    pub fn new(skill: Skill) -> Self {
        Self {
            skill,
            messages: vec![Message::system(&skill.prompt)],
            tool_results: HashMap::new(),
            started_at: Instant::now(),
        }
    }
    
    /// Vérifie si un outil est autorisé
    pub fn is_tool_allowed(&self, tool: &str) -> bool {
        // Interdit explicitement
        if self.skill.config.denied_tools.contains(&tool.to_string()) {
            return false;
        }
        
        // Autorisé explicitement ou liste vide = tout autorisé
        if self.skill.config.allowed_tools.is_empty() {
            return true;
        }
        
        self.skill.config.allowed_tools.contains(&tool.to_string())
    }
    
    /// Vérifie si le timeout est dépassé
    pub fn is_timed_out(&self) -> bool {
        if let Some(timeout) = self.skill.config.timeout {
            self.started_at.elapsed().as_secs() > timeout
        } else {
            false
        }
    }
}
```

### 5. Example SKILL.toml

```toml
# .cortex/skills/code-review/SKILL.toml

name = "code-review"
description = "Expert code reviewer focusing on security and performance"
version = "1.0.0"

# Configuration
model = "claude-sonnet-4"
reasoning_effort = "high"
auto_allowed = true
timeout = 300

# Tools
allowed_tools = ["Read", "Grep", "Glob", "LS"]
denied_tools = ["Execute", "Create", "Edit"]

# Metadata
author = "Cortex Team"
icon = "🔍"
tags = ["review", "security", "quality"]
```

```markdown
<!-- .cortex/skills/code-review/skill.md -->

You are an expert code reviewer with deep knowledge of security vulnerabilities,
performance optimizations, and code quality best practices.

## Review Guidelines

1. **Security First**: Look for potential vulnerabilities (XSS, SQL injection, etc.)
2. **Performance**: Identify inefficient patterns and suggest optimizations
3. **Maintainability**: Check for code smells and suggest refactoring
4. **Testing**: Verify adequate test coverage

## Output Format

For each issue found:
- **[P0-P3]** Priority level
- **File:Line** Location
- **Issue** Clear description
- **Suggestion** How to fix
```

## Tests

```rust
#[cfg(test)]
mod tests {
    #[test]
    fn test_parse_skill_toml() {
        let dir = tempdir::TempDir::new("test").unwrap();
        let skill_dir = dir.path().join("my-skill");
        fs::create_dir_all(&skill_dir).unwrap();
        
        fs::write(skill_dir.join("SKILL.toml"), r#"
            name = "test-skill"
            description = "Test skill"
        "#).unwrap();
        
        let skill = parse_skill_toml(&skill_dir.join("SKILL.toml")).unwrap();
        assert_eq!(skill.name, "test-skill");
    }
    
    #[tokio::test]
    async fn test_skill_manager_load() {
        let dir = tempdir::TempDir::new("test").unwrap();
        // Setup test skills...
        
        let mut manager = SkillManager::new(vec![dir.path().to_path_buf()]);
        manager.load_all().await.unwrap();
        
        assert!(!manager.list().await.is_empty());
    }
    
    #[test]
    fn test_tool_filtering() {
        let skill = Skill {
            config: SkillConfig {
                allowed_tools: vec!["Read".into(), "Grep".into()],
                denied_tools: vec!["Execute".into()],
                ..Default::default()
            },
            ..Default::default()
        };
        
        let ctx = SkillContext::new(skill);
        assert!(ctx.is_tool_allowed("Read"));
        assert!(!ctx.is_tool_allowed("Execute"));
        assert!(!ctx.is_tool_allowed("Create"));
    }
    
    #[tokio::test]
    async fn test_wildcard_matching() {
        let mut manager = SkillManager::new(vec![]);
        // Add test skills with IDs: "code-review", "code-lint", "test-runner"
        
        let matches = manager.match_pattern("code-*").await;
        assert_eq!(matches.len(), 2);
    }
}
```

## Critères de Succès

- [ ] SKILL.toml parser fonctionne
- [ ] Hot reloading fonctionne
- [ ] Context isolation fonctionne
- [ ] Wildcard patterns fonctionnent
- [ ] Skills auto-allowed fonctionne
- [ ] Tests passent

## Estimation

| Tâche | Durée |
|-------|-------|
| Skill definition | 0.5 jour |
| SKILL.toml parser | 1 jour |
| Skill manager | 1.5 jours |
| Hot reloading | 1 jour |
| Context isolation | 1 jour |
| Tests et documentation | 0.5 jour |
| **Total** | **5.5 jours** |

---

*Agent autonome - Pas de dépendance externe*
