# AGENT_8: MCP Registry Browser

## Mission

Implémenter un browser interactif pour 30+ serveurs MCP pré-configurés avec installation en un clic.

## Contexte

**Priorité:** 🟠 Important  
**Effort estimé:** 4-5 jours développeur  
**Présent dans:** Droid

## Objectifs Spécifiques

### 1. Registry Data Structure

```rust
// cortex-mcp-client/src/registry/mod.rs

pub mod data;
pub mod browser;
pub mod installer;

// cortex-mcp-client/src/registry/data.rs

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpRegistry {
    pub version: String,
    pub servers: Vec<McpServerEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServerEntry {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: McpCategory,
    pub install: InstallMethod,
    pub config_template: Option<serde_json::Value>,
    pub required_env: Vec<String>,
    pub homepage: Option<String>,
    pub icon: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum McpCategory {
    Development,
    Database,
    Security,
    Productivity,
    Communication,
    Cloud,
    Other,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum InstallMethod {
    Npx { package: String },
    Pip { package: String },
    Docker { image: String },
    Binary { url: String },
}

impl McpRegistry {
    /// Charge le registry depuis le fichier embarqué
    pub fn load() -> Self {
        let data = include_str!("registry.json");
        serde_json::from_str(data).expect("Invalid registry data")
    }
    
    /// Filtre par catégorie
    pub fn by_category(&self, category: McpCategory) -> Vec<&McpServerEntry> {
        self.servers.iter()
            .filter(|s| s.category == category)
            .collect()
    }
    
    /// Recherche par nom ou description
    pub fn search(&self, query: &str) -> Vec<&McpServerEntry> {
        let query = query.to_lowercase();
        self.servers.iter()
            .filter(|s| {
                s.name.to_lowercase().contains(&query) ||
                s.description.to_lowercase().contains(&query)
            })
            .collect()
    }
}
```

### 2. Registry JSON

```json
// cortex-mcp-client/src/registry/registry.json
{
  "version": "1.0.0",
  "servers": [
    {
      "id": "playwright",
      "name": "Playwright",
      "description": "Browser automation and testing",
      "category": "Development",
      "install": { "Npx": { "package": "@anthropic/mcp-playwright" } },
      "config_template": {
        "headless": true
      },
      "required_env": [],
      "homepage": "https://playwright.dev"
    },
    {
      "id": "supabase",
      "name": "Supabase",
      "description": "PostgreSQL database with realtime",
      "category": "Database",
      "install": { "Npx": { "package": "supabase-mcp" } },
      "required_env": ["SUPABASE_URL", "SUPABASE_KEY"],
      "homepage": "https://supabase.com"
    },
    {
      "id": "mongodb",
      "name": "MongoDB",
      "description": "NoSQL document database",
      "category": "Database",
      "install": { "Npx": { "package": "mongodb-mcp" } },
      "required_env": ["MONGODB_URI"]
    },
    {
      "id": "prisma",
      "name": "Prisma",
      "description": "Database ORM and migrations",
      "category": "Database",
      "install": { "Npx": { "package": "prisma-mcp" } },
      "required_env": ["DATABASE_URL"]
    },
    {
      "id": "neon",
      "name": "Neon",
      "description": "Serverless PostgreSQL",
      "category": "Database",
      "install": { "Npx": { "package": "neon-mcp" } },
      "required_env": ["NEON_API_KEY"]
    },
    {
      "id": "snyk",
      "name": "Snyk",
      "description": "Security vulnerability scanning",
      "category": "Security",
      "install": { "Npx": { "package": "snyk-mcp" } },
      "required_env": ["SNYK_TOKEN"]
    },
    {
      "id": "semgrep",
      "name": "Semgrep",
      "description": "Static analysis security scanner",
      "category": "Security",
      "install": { "Pip": { "package": "semgrep-mcp" } },
      "required_env": []
    },
    {
      "id": "linear",
      "name": "Linear",
      "description": "Project management and issue tracking",
      "category": "Productivity",
      "install": { "Npx": { "package": "linear-mcp" } },
      "required_env": ["LINEAR_API_KEY"]
    },
    {
      "id": "notion",
      "name": "Notion",
      "description": "Workspace and documentation",
      "category": "Productivity",
      "install": { "Npx": { "package": "notion-mcp" } },
      "required_env": ["NOTION_API_KEY"]
    },
    {
      "id": "slack",
      "name": "Slack",
      "description": "Team communication",
      "category": "Communication",
      "install": { "Npx": { "package": "slack-mcp" } },
      "required_env": ["SLACK_BOT_TOKEN"]
    },
    {
      "id": "vercel",
      "name": "Vercel",
      "description": "Deployment and hosting",
      "category": "Cloud",
      "install": { "Npx": { "package": "vercel-mcp" } },
      "required_env": ["VERCEL_TOKEN"]
    },
    {
      "id": "github",
      "name": "GitHub",
      "description": "Code hosting and collaboration",
      "category": "Development",
      "install": { "Npx": { "package": "github-mcp" } },
      "required_env": ["GITHUB_TOKEN"]
    },
    {
      "id": "braintrust",
      "name": "Braintrust",
      "description": "AI evaluation and monitoring",
      "category": "Development",
      "install": { "Npx": { "package": "braintrust-mcp" } },
      "required_env": ["BRAINTRUST_API_KEY"]
    },
    {
      "id": "honeycomb",
      "name": "Honeycomb",
      "description": "Observability and debugging",
      "category": "Development",
      "install": { "Npx": { "package": "honeycomb-mcp" } },
      "required_env": ["HONEYCOMB_API_KEY"]
    },
    {
      "id": "stripe",
      "name": "Stripe",
      "description": "Payment processing",
      "category": "Cloud",
      "install": { "Npx": { "package": "stripe-mcp" } },
      "required_env": ["STRIPE_API_KEY"]
    }
  ]
}
```

### 3. TUI Browser

```rust
// cortex-tui/src/views/mcp_registry.rs

use ratatui::widgets::{List, ListItem, Paragraph, Block, Borders};

pub struct McpRegistryView {
    registry: McpRegistry,
    selected_category: Option<McpCategory>,
    selected_server: usize,
    search_query: String,
    installing: Option<String>,
}

impl McpRegistryView {
    pub fn new() -> Self {
        Self {
            registry: McpRegistry::load(),
            selected_category: None,
            selected_server: 0,
            search_query: String::new(),
            installing: None,
        }
    }
    
    pub fn render(&self, frame: &mut Frame, area: Rect) {
        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(30),
                Constraint::Percentage(70),
            ])
            .split(area);
        
        // Liste des catégories
        self.render_categories(frame, chunks[0]);
        
        // Liste des serveurs
        self.render_servers(frame, chunks[1]);
    }
    
    fn render_categories(&self, frame: &mut Frame, area: Rect) {
        let categories: Vec<ListItem> = [
            ("📦 All", None),
            ("🔧 Development", Some(McpCategory::Development)),
            ("🗃️ Database", Some(McpCategory::Database)),
            ("🔒 Security", Some(McpCategory::Security)),
            ("📋 Productivity", Some(McpCategory::Productivity)),
            ("💬 Communication", Some(McpCategory::Communication)),
            ("☁️ Cloud", Some(McpCategory::Cloud)),
        ]
        .iter()
        .map(|(name, cat)| {
            let style = if *cat == self.selected_category {
                Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };
            ListItem::new(*name).style(style)
        })
        .collect();
        
        let list = List::new(categories)
            .block(Block::default().title("Categories").borders(Borders::ALL));
        
        frame.render_widget(list, area);
    }
    
    fn render_servers(&self, frame: &mut Frame, area: Rect) {
        let servers = self.filtered_servers();
        
        let items: Vec<ListItem> = servers.iter().enumerate().map(|(i, server)| {
            let style = if i == self.selected_server {
                Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };
            
            let installed = self.is_installed(&server.id);
            let prefix = if installed { "✓ " } else { "  " };
            
            ListItem::new(format!("{}{} - {}", prefix, server.name, server.description))
                .style(style)
        }).collect();
        
        let list = List::new(items)
            .block(Block::default()
                .title(format!("MCP Servers ({} total)", servers.len()))
                .borders(Borders::ALL));
        
        frame.render_widget(list, area);
    }
    
    fn filtered_servers(&self) -> Vec<&McpServerEntry> {
        let mut servers: Vec<_> = match self.selected_category {
            Some(cat) => self.registry.by_category(cat),
            None => self.registry.servers.iter().collect(),
        };
        
        if !self.search_query.is_empty() {
            servers = self.registry.search(&self.search_query);
        }
        
        servers
    }
    
    pub fn handle_key(&mut self, key: KeyCode) -> Option<McpRegistryAction> {
        match key {
            KeyCode::Up => {
                self.selected_server = self.selected_server.saturating_sub(1);
                None
            }
            KeyCode::Down => {
                let max = self.filtered_servers().len().saturating_sub(1);
                self.selected_server = (self.selected_server + 1).min(max);
                None
            }
            KeyCode::Enter => {
                let servers = self.filtered_servers();
                if let Some(server) = servers.get(self.selected_server) {
                    Some(McpRegistryAction::Install(server.id.clone()))
                } else {
                    None
                }
            }
            KeyCode::Char('/') => {
                Some(McpRegistryAction::StartSearch)
            }
            _ => None,
        }
    }
}

pub enum McpRegistryAction {
    Install(String),
    StartSearch,
}
```

### 4. Installer

```rust
// cortex-mcp-client/src/registry/installer.rs

pub struct McpInstaller {
    config_path: PathBuf,
}

impl McpInstaller {
    pub async fn install(&self, entry: &McpServerEntry) -> Result<()> {
        // Vérifier les variables d'environnement requises
        for env_var in &entry.required_env {
            if std::env::var(env_var).is_err() {
                return Err(anyhow!(
                    "Missing required environment variable: {}\n\
                     Please set it before installing this MCP server.",
                    env_var
                ));
            }
        }
        
        // Générer la configuration
        let config = self.generate_config(entry)?;
        
        // Ajouter au fichier de configuration MCP
        self.add_to_config(&entry.id, config).await?;
        
        Ok(())
    }
    
    fn generate_config(&self, entry: &McpServerEntry) -> Result<serde_json::Value> {
        let command = match &entry.install {
            InstallMethod::Npx { package } => {
                json!({
                    "command": "npx",
                    "args": ["-y", package]
                })
            }
            InstallMethod::Pip { package } => {
                json!({
                    "command": "python",
                    "args": ["-m", package]
                })
            }
            InstallMethod::Docker { image } => {
                json!({
                    "command": "docker",
                    "args": ["run", "-i", "--rm", image]
                })
            }
            InstallMethod::Binary { url } => {
                // Télécharger et configurer
                json!({
                    "command": self.download_binary(url)?,
                    "args": []
                })
            }
        };
        
        let mut config = command;
        
        // Ajouter le template de config si présent
        if let Some(template) = &entry.config_template {
            config["config"] = template.clone();
        }
        
        Ok(config)
    }
    
    async fn add_to_config(&self, id: &str, config: serde_json::Value) -> Result<()> {
        let mut mcp_config = self.load_mcp_config().await?;
        
        mcp_config["mcpServers"][id] = config;
        
        let content = serde_json::to_string_pretty(&mcp_config)?;
        fs::write(&self.config_path, content).await?;
        
        Ok(())
    }
}
```

## Tests

```rust
#[cfg(test)]
mod tests {
    #[test]
    fn test_registry_load() {
        let registry = McpRegistry::load();
        assert!(!registry.servers.is_empty());
    }
    
    #[test]
    fn test_registry_search() {
        let registry = McpRegistry::load();
        let results = registry.search("database");
        assert!(!results.is_empty());
    }
    
    #[test]
    fn test_registry_by_category() {
        let registry = McpRegistry::load();
        let dev_servers = registry.by_category(McpCategory::Development);
        assert!(!dev_servers.is_empty());
    }
}
```

## Critères de Succès

- [ ] Registry avec 15+ serveurs pré-configurés
- [ ] Browser TUI fonctionnel
- [ ] Installation en un clic
- [ ] Gestion des variables d'environnement
- [ ] Tests passent

## Estimation

| Tâche | Durée |
|-------|-------|
| Registry data structure | 0.5 jour |
| Registry JSON (15+ servers) | 1 jour |
| TUI Browser | 1.5 jours |
| Installer | 1 jour |
| Tests et documentation | 0.5 jour |
| **Total** | **4.5 jours** |

---

*Agent autonome - Pas de dépendance externe*
