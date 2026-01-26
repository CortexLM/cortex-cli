# Skills vs Plugins: Analyse Comparative

## Philosophies Differentes

| Aspect | Codex (Skills) | Cortex (Plugins) |
|--------|---------------|------------------|
| **Paradigme** | Static, markdown-first | Dynamic, code-first |
| **Declenchement** | Implicite via `$skill` | Explicite via tool call |
| **Instructions** | AGENTS.md hierarchique | Aucun equivalent |
| **Chargement** | Progressive disclosure | Full load |
| **Extensibilite** | Fichiers Markdown | Traits Rust |

## Fonctionnalites Codex Manquantes dans Cortex

### 1. Format SKILL.md ❌
**Codex**:
```yaml
---
name: skill-installer
description: Install Codex skills from curated list
metadata:
  short-description: Install skills
---

# Instructions markdown ici
```

**Implementation requise**:
```rust
// cortex-engine/src/skills/skill_file.rs
#[derive(Deserialize)]
pub struct SkillFrontmatter {
    pub name: String,
    pub description: String,
    pub metadata: Option<SkillMetadata>,
}

pub fn parse_skill_file(path: &Path) -> Result<Skill> {
    let content = fs::read_to_string(path)?;
    let (frontmatter, body) = extract_yaml_frontmatter(&content)?;
    let meta: SkillFrontmatter = serde_yaml::from_str(&frontmatter)?;
    Ok(Skill {
        name: meta.name,
        description: meta.description,
        body,
        path: path.to_path_buf(),
    })
}
```

### 2. Skill Mentions ($skill_name) ❌
**Codex**: 
- Utilisateur ecrit `$skill-name` dans le prompt
- Systeme detecte et injecte le skill dans le contexte

**Implementation requise**:
```rust
// cortex-tui/src/skills/mentions.rs
pub fn detect_skill_mentions(input: &str) -> Vec<String> {
    let re = Regex::new(r"\$([a-zA-Z0-9_-]+)").unwrap();
    re.captures_iter(input)
        .map(|cap| cap[1].to_string())
        .collect()
}

pub async fn build_skill_injections(
    mentions: &[String],
    skills: &SkillRegistry,
) -> Vec<SkillInjection> {
    mentions.iter()
        .filter_map(|name| skills.get(name))
        .map(|skill| SkillInjection {
            name: skill.name.clone(),
            content: skill.body.clone(),
        })
        .collect()
}
```

### 3. AGENTS.md Hierarchique ❌
**Codex**:
- `~/.codex/AGENTS.md` - Global
- `<repo>/AGENTS.md` - Projet
- `<cwd>/AGENTS.md` - Sous-dossier
- Precedence: Plus profond gagne

**Implementation requise**:
```rust
// cortex-engine/src/agents_md.rs
pub fn load_agents_md_hierarchy(cwd: &Path, home: &Path) -> Vec<AgentsInstruction> {
    let mut instructions = Vec::new();
    
    // Global
    let global = home.join("AGENTS.md");
    if global.exists() {
        instructions.push(AgentsInstruction::load(&global, Scope::Global));
    }
    
    // Repo root
    if let Some(repo_root) = find_git_root(cwd) {
        let repo = repo_root.join("AGENTS.md");
        if repo.exists() {
            instructions.push(AgentsInstruction::load(&repo, Scope::Repo));
        }
    }
    
    // CWD and ancestors
    for ancestor in cwd.ancestors() {
        let local = ancestor.join("AGENTS.md");
        if local.exists() {
            instructions.push(AgentsInstruction::load(&local, Scope::Local));
        }
    }
    
    instructions
}
```

### 4. Hierarchie de Scopes ❌
**Codex**:
```
SkillScope::Repo    → .codex/skills/
SkillScope::User    → $CODEX_HOME/skills/
SkillScope::System  → $CODEX_HOME/skills/.system/
SkillScope::Admin   → /etc/codex/skills/
```

**Cortex actuel**: Seulement global (`~/.config/cortex/plugins`)

### 5. Progressive Disclosure ❌
**Codex**:
- Level 1: Metadata (~100 mots) - toujours en contexte
- Level 2: Body (<5k mots) - quand skill trigger
- Level 3: Resources - as needed

**Cortex**: Plugin charge entierement

## Avantages Cortex (A Conserver)

### Plugin Trait Dynamique
```rust
pub trait Plugin: Send + Sync {
    fn info(&self) -> &PluginInfo;
    async fn init(&mut self) -> Result<()>;
    async fn shutdown(&mut self) -> Result<()>;
    fn tools(&self) -> Vec<PluginTool>;
    async fn execute_tool(&self, name: &str, args: Value, ctx: &PluginContext) -> Result<Value>;
    fn hooks(&self) -> Vec<PluginHook>;
}
```

### Hook System
```rust
// Evenements interceptables
tool.execute.before   // Modifier args avant execution
tool.execute.after    // Modifier output apres execution
chat.message          // Traiter messages chat
permission.ask        // Override decisions permissions
```

### Capabilities
```rust
pub enum PluginCapability {
    Tools,       // Outils custom
    Hooks,       // Interception comportement
    Formatters,  // Formatage output
    Commands,    // Commandes CLI
    Agents,      // Agents custom
}
```

## Recommandation: Approche Hybride

Cortex devrait implementer les skills Codex **EN PLUS** du systeme de plugins:

1. **Ajouter support SKILL.md** - Format simple pour instructions
2. **Ajouter `$skill` mentions** - UX intuitive
3. **Ajouter AGENTS.md** - Instructions projet
4. **Conserver plugins** - Pour extensibilite avancee

```
cortex-engine/
├── src/
│   ├── skills/           # NEW: Support SKILL.md
│   │   ├── loader.rs
│   │   ├── mentions.rs
│   │   └── injection.rs
│   ├── agents_md.rs      # NEW: AGENTS.md
│   └── plugin/           # EXISTANT: Plugins dynamiques
```

## Priorite d'Implementation

| Tache | Priorite | Effort |
|-------|----------|--------|
| Skill mentions ($) | **CRITIQUE** | Moyen |
| AGENTS.md | **HAUTE** | Faible |
| Format SKILL.md | Moyenne | Faible |
| Hierarchie scopes | Basse | Moyen |
| Progressive disclosure | Basse | Moyen |
