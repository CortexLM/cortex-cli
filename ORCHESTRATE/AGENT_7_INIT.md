# AGENT_7: /init Auto-AGENTS.md

## Mission

Améliorer la commande `/init` pour analyser intelligemment le projet et générer un fichier AGENTS.md complet.

## Contexte

**Priorité:** 🟠 Important  
**Effort estimé:** 3-4 jours développeur  
**Présent dans:** OpenCode

## État Actuel dans cortex-cli

### Ce qui existe déjà ✅

- `/init` dans le registre de commandes
- Support de AGENTS.md/CLAUDE.md basique

### Ce qui manque ❌

- Analyse automatique de la structure
- Détection de patterns de code
- Découverte des commandes build/test
- Support hiérarchique multiple AGENTS.md

## Objectifs Spécifiques

### 1. Project Analyzer

```rust
// cortex-core/src/init/analyzer.rs

pub struct ProjectAnalyzer {
    root: PathBuf,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProjectAnalysis {
    pub language: ProjectLanguage,
    pub framework: Option<String>,
    pub build_commands: Vec<BuildCommand>,
    pub test_commands: Vec<String>,
    pub structure: ProjectStructure,
    pub patterns: Vec<CodePattern>,
    pub dependencies: Vec<Dependency>,
}

impl ProjectAnalyzer {
    pub async fn analyze(&self) -> Result<ProjectAnalysis> {
        let language = self.detect_language().await?;
        let framework = self.detect_framework(&language).await?;
        let build_commands = self.discover_build_commands(&language).await?;
        let test_commands = self.discover_test_commands(&language).await?;
        let structure = self.analyze_structure().await?;
        let patterns = self.detect_patterns(&language).await?;
        let dependencies = self.parse_dependencies(&language).await?;
        
        Ok(ProjectAnalysis {
            language,
            framework,
            build_commands,
            test_commands,
            structure,
            patterns,
            dependencies,
        })
    }
    
    async fn detect_language(&self) -> Result<ProjectLanguage> {
        // Détecter selon les fichiers présents
        if self.root.join("Cargo.toml").exists() {
            return Ok(ProjectLanguage::Rust);
        }
        if self.root.join("package.json").exists() {
            return Ok(ProjectLanguage::TypeScript);
        }
        if self.root.join("pyproject.toml").exists() || self.root.join("setup.py").exists() {
            return Ok(ProjectLanguage::Python);
        }
        if self.root.join("go.mod").exists() {
            return Ok(ProjectLanguage::Go);
        }
        // ... etc
        Ok(ProjectLanguage::Unknown)
    }
    
    async fn discover_build_commands(&self, lang: &ProjectLanguage) -> Result<Vec<BuildCommand>> {
        let mut commands = Vec::new();
        
        match lang {
            ProjectLanguage::Rust => {
                commands.push(BuildCommand::new("check", "cargo check"));
                commands.push(BuildCommand::new("build", "cargo build --release"));
                commands.push(BuildCommand::new("fmt", "cargo fmt --check"));
            }
            ProjectLanguage::TypeScript => {
                if self.root.join("package.json").exists() {
                    let pkg = self.parse_package_json().await?;
                    if let Some(scripts) = pkg.scripts {
                        if scripts.contains_key("build") {
                            commands.push(BuildCommand::new("build", "npm run build"));
                        }
                        if scripts.contains_key("lint") {
                            commands.push(BuildCommand::new("lint", "npm run lint"));
                        }
                    }
                }
            }
            // ... etc
        }
        
        Ok(commands)
    }
    
    async fn detect_patterns(&self, lang: &ProjectLanguage) -> Result<Vec<CodePattern>> {
        let mut patterns = Vec::new();
        
        // Détecter les patterns architecturaux
        if self.root.join("src/lib.rs").exists() {
            patterns.push(CodePattern::LibraryCrate);
        }
        if self.root.join("src/main.rs").exists() {
            patterns.push(CodePattern::BinaryCrate);
        }
        if glob::glob(&format!("{}/**/mod.rs", self.root.display()))?.count() > 0 {
            patterns.push(CodePattern::ModulePattern);
        }
        
        Ok(patterns)
    }
}
```

### 2. AGENTS.md Generator

```rust
// cortex-core/src/init/generator.rs

pub struct AgentsGenerator {
    analysis: ProjectAnalysis,
}

impl AgentsGenerator {
    pub fn generate(&self) -> String {
        let mut content = String::new();
        
        // Header
        content.push_str(&self.generate_header());
        
        // Project Overview
        content.push_str(&self.generate_overview());
        
        // Build & Test Commands
        content.push_str(&self.generate_commands());
        
        // Code Patterns
        content.push_str(&self.generate_patterns());
        
        // Directory Structure
        content.push_str(&self.generate_structure());
        
        // Conventions
        content.push_str(&self.generate_conventions());
        
        content
    }
    
    fn generate_header(&self) -> String {
        format!(
            "# AGENTS.md\n\n\
             > Auto-generated by Cortex CLI on {}\n\n\
             This file provides context about the project for AI coding assistants.\n\n",
            chrono::Utc::now().format("%Y-%m-%d")
        )
    }
    
    fn generate_overview(&self) -> String {
        format!(
            "## Project Overview\n\n\
             - **Language:** {}\n\
             - **Framework:** {}\n\n",
            self.analysis.language,
            self.analysis.framework.as_deref().unwrap_or("None"),
        )
    }
    
    fn generate_commands(&self) -> String {
        let mut s = String::from("## Commands\n\n");
        
        if !self.analysis.build_commands.is_empty() {
            s.push_str("### Build\n\n");
            for cmd in &self.analysis.build_commands {
                s.push_str(&format!("- **{}:** `{}`\n", cmd.name, cmd.command));
            }
            s.push('\n');
        }
        
        if !self.analysis.test_commands.is_empty() {
            s.push_str("### Test\n\n");
            for cmd in &self.analysis.test_commands {
                s.push_str(&format!("- `{}`\n", cmd));
            }
            s.push('\n');
        }
        
        s
    }
    
    fn generate_structure(&self) -> String {
        let mut s = String::from("## Directory Structure\n\n```\n");
        
        for entry in &self.analysis.structure.entries {
            s.push_str(&format!(
                "{}{} {}\n",
                "  ".repeat(entry.depth),
                if entry.is_dir { "📁" } else { "📄" },
                entry.name,
            ));
        }
        
        s.push_str("```\n\n");
        s
    }
    
    fn generate_patterns(&self) -> String {
        if self.analysis.patterns.is_empty() {
            return String::new();
        }
        
        let mut s = String::from("## Code Patterns\n\n");
        
        for pattern in &self.analysis.patterns {
            s.push_str(&format!("- {}\n", pattern.description()));
        }
        
        s.push('\n');
        s
    }
    
    fn generate_conventions(&self) -> String {
        let mut s = String::from("## Conventions\n\n");
        
        // Conventions basées sur le langage
        match self.analysis.language {
            ProjectLanguage::Rust => {
                s.push_str("- Use `rustfmt` for formatting\n");
                s.push_str("- Follow Rust API guidelines\n");
                s.push_str("- Document public items with `///`\n");
            }
            ProjectLanguage::TypeScript => {
                s.push_str("- Use ESLint/Prettier for formatting\n");
                s.push_str("- Prefer TypeScript strict mode\n");
            }
            _ => {}
        }
        
        s.push('\n');
        s
    }
}
```

### 3. Multiple AGENTS.md Support

```rust
// cortex-core/src/init/hierarchy.rs

pub struct AgentsHierarchy {
    files: Vec<AgentsFile>,
}

#[derive(Debug)]
pub struct AgentsFile {
    pub path: PathBuf,
    pub scope: AgentsScope,
    pub content: String,
}

#[derive(Debug, PartialEq)]
pub enum AgentsScope {
    Global,   // ~/.cortex/AGENTS.md
    Project,  // <project>/AGENTS.md
    Local,    // <project>/.cortex/AGENTS.md
}

impl AgentsHierarchy {
    /// Charge tous les AGENTS.md applicables (du plus général au plus spécifique)
    pub async fn load(project_root: &Path) -> Result<Self> {
        let mut files = Vec::new();
        
        // Global
        let global_path = dirs::config_dir()
            .unwrap_or_default()
            .join("cortex/AGENTS.md");
        if global_path.exists() {
            files.push(AgentsFile {
                path: global_path.clone(),
                scope: AgentsScope::Global,
                content: fs::read_to_string(&global_path).await?,
            });
        }
        
        // Project root
        let project_path = project_root.join("AGENTS.md");
        if project_path.exists() {
            files.push(AgentsFile {
                path: project_path.clone(),
                scope: AgentsScope::Project,
                content: fs::read_to_string(&project_path).await?,
            });
        }
        
        // Local .cortex/
        let local_path = project_root.join(".cortex/AGENTS.md");
        if local_path.exists() {
            files.push(AgentsFile {
                path: local_path.clone(),
                scope: AgentsScope::Local,
                content: fs::read_to_string(&local_path).await?,
            });
        }
        
        // Support CLAUDE.md aussi
        for alt_name in &["CLAUDE.md", ".claude/CLAUDE.md"] {
            let alt_path = project_root.join(alt_name);
            if alt_path.exists() {
                files.push(AgentsFile {
                    path: alt_path.clone(),
                    scope: AgentsScope::Project,
                    content: fs::read_to_string(&alt_path).await?,
                });
            }
        }
        
        Ok(Self { files })
    }
    
    /// Combine tous les fichiers en un seul contexte
    pub fn combined(&self) -> String {
        self.files
            .iter()
            .map(|f| format!("<!-- {} -->\n{}", f.path.display(), f.content))
            .collect::<Vec<_>>()
            .join("\n\n---\n\n")
    }
}
```

### 4. /init Command Handler

```rust
// cortex-tui/src/commands/executor.rs

async fn handle_init(session: &mut Session, force: bool) -> Result<()> {
    let output_path = session.cwd.join("AGENTS.md");
    
    // Vérifier si le fichier existe
    if output_path.exists() && !force {
        return Err(anyhow!(
            "AGENTS.md already exists. Use `/init --force` to overwrite."
        ));
    }
    
    // Analyser le projet
    session.add_system_message("🔍 Analyzing project...");
    let analyzer = ProjectAnalyzer::new(&session.cwd);
    let analysis = analyzer.analyze().await?;
    
    // Générer le contenu
    session.add_system_message("📝 Generating AGENTS.md...");
    let generator = AgentsGenerator::new(analysis);
    let content = generator.generate();
    
    // Écrire le fichier
    fs::write(&output_path, &content).await?;
    
    session.add_system_message(format!(
        "✅ Created AGENTS.md with {} lines",
        content.lines().count()
    ));
    
    Ok(())
}
```

## Tests

```rust
#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn test_detect_rust_project() {
        let dir = tempdir::TempDir::new("test").unwrap();
        fs::write(dir.path().join("Cargo.toml"), "[package]").await.unwrap();
        
        let analyzer = ProjectAnalyzer::new(dir.path());
        let analysis = analyzer.analyze().await.unwrap();
        
        assert_eq!(analysis.language, ProjectLanguage::Rust);
    }
    
    #[test]
    fn test_generate_agents_md() {
        let analysis = ProjectAnalysis {
            language: ProjectLanguage::Rust,
            framework: None,
            build_commands: vec![
                BuildCommand::new("build", "cargo build"),
            ],
            test_commands: vec!["cargo test".into()],
            structure: ProjectStructure::default(),
            patterns: vec![],
            dependencies: vec![],
        };
        
        let generator = AgentsGenerator::new(analysis);
        let content = generator.generate();
        
        assert!(content.contains("## Project Overview"));
        assert!(content.contains("cargo build"));
    }
    
    #[tokio::test]
    async fn test_hierarchy_loading() {
        let dir = tempdir::TempDir::new("test").unwrap();
        fs::write(dir.path().join("AGENTS.md"), "# Project").await.unwrap();
        fs::create_dir_all(dir.path().join(".cortex")).await.unwrap();
        fs::write(dir.path().join(".cortex/AGENTS.md"), "# Local").await.unwrap();
        
        let hierarchy = AgentsHierarchy::load(dir.path()).await.unwrap();
        
        assert_eq!(hierarchy.files.len(), 2);
    }
}
```

## Critères de Succès

- [ ] Détection automatique du langage
- [ ] Découverte des commandes build/test
- [ ] Génération de AGENTS.md complet
- [ ] Support hiérarchique
- [ ] `/init --force` fonctionne
- [ ] Tests passent

## Estimation

| Tâche | Durée |
|-------|-------|
| Project analyzer | 1.5 jours |
| AGENTS.md generator | 1 jour |
| Hierarchy support | 0.5 jour |
| Tests et documentation | 0.5 jour |
| **Total** | **3.5 jours** |

---

*Agent autonome - Pas de dépendance externe*
