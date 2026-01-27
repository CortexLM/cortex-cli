# AGENT_5: Linear/Jira Integration

## Mission

Implémenter des intégrations avec Linear et Jira pour lecture automatique de tickets depuis les liens collés dans les prompts.

## Contexte

**Priorité:** 🟠 Important  
**Effort estimé:** 5-6 jours développeur  
**Présent dans:** Droid

## Objectifs Spécifiques

### 1. Structure du Module

```
cortex-integrations/
├── linear/
│   ├── Cargo.toml
│   └── src/
│       ├── lib.rs
│       ├── client.rs      # API client
│       ├── types.rs       # Types Linear
│       └── parser.rs      # URL parser
└── jira/
    ├── Cargo.toml
    └── src/
        ├── lib.rs
        ├── client.rs
        ├── types.rs
        └── parser.rs
```

### 2. Linear Client

```rust
// cortex-integrations/linear/src/client.rs

use graphql_client::GraphQLQuery;

pub struct LinearClient {
    api_key: String,
    http: reqwest::Client,
}

impl LinearClient {
    pub fn new(api_key: &str) -> Self {
        Self {
            api_key: api_key.to_string(),
            http: reqwest::Client::new(),
        }
    }
    
    /// Récupère un issue par ID
    pub async fn get_issue(&self, id: &str) -> Result<LinearIssue> {
        let query = IssueQuery::build_query(issue_query::Variables {
            id: id.to_string(),
        });
        
        let response = self.http
            .post("https://api.linear.app/graphql")
            .header("Authorization", &self.api_key)
            .json(&query)
            .send()
            .await?;
            
        let data: graphql_client::Response<issue_query::ResponseData> = 
            response.json().await?;
            
        Ok(data.data.unwrap().issue.into())
    }
    
    /// Ajoute un commentaire
    pub async fn add_comment(&self, issue_id: &str, body: &str) -> Result<()> {
        // GraphQL mutation
    }
    
    /// Met à jour le status
    pub async fn update_status(&self, issue_id: &str, status: &str) -> Result<()> {
        // GraphQL mutation
    }
}
```

### 3. Jira Client

```rust
// cortex-integrations/jira/src/client.rs

pub struct JiraClient {
    base_url: String,
    email: String,
    api_token: String,
    http: reqwest::Client,
}

impl JiraClient {
    pub fn new(base_url: &str, email: &str, api_token: &str) -> Self {
        Self {
            base_url: base_url.to_string(),
            email: email.to_string(),
            api_token: api_token.to_string(),
            http: reqwest::Client::new(),
        }
    }
    
    /// Récupère un issue par key (e.g., "PROJ-123")
    pub async fn get_issue(&self, key: &str) -> Result<JiraIssue> {
        let url = format!("{}/rest/api/3/issue/{}", self.base_url, key);
        
        let response = self.http
            .get(&url)
            .basic_auth(&self.email, Some(&self.api_token))
            .send()
            .await?;
            
        let data: JiraIssueResponse = response.json().await?;
        Ok(data.into())
    }
    
    /// Ajoute un commentaire
    pub async fn add_comment(&self, key: &str, body: &str) -> Result<()> {
        let url = format!("{}/rest/api/3/issue/{}/comment", self.base_url, key);
        
        self.http
            .post(&url)
            .basic_auth(&self.email, Some(&self.api_token))
            .json(&json!({
                "body": {
                    "type": "doc",
                    "version": 1,
                    "content": [{"type": "paragraph", "content": [{"type": "text", "text": body}]}]
                }
            }))
            .send()
            .await?;
            
        Ok(())
    }
}
```

### 4. URL Parser

```rust
// cortex-integrations/linear/src/parser.rs

use regex::Regex;

lazy_static! {
    static ref LINEAR_URL: Regex = Regex::new(
        r"https://linear\.app/([^/]+)/issue/([A-Z]+-\d+)"
    ).unwrap();
    
    static ref LINEAR_SHORT: Regex = Regex::new(
        r"\b([A-Z]+-\d+)\b"
    ).unwrap();
}

pub fn extract_linear_issues(text: &str) -> Vec<LinearRef> {
    let mut refs = Vec::new();
    
    // URLs complètes
    for cap in LINEAR_URL.captures_iter(text) {
        refs.push(LinearRef {
            workspace: cap[1].to_string(),
            id: cap[2].to_string(),
        });
    }
    
    // Références courtes (si workspace configuré)
    for cap in LINEAR_SHORT.captures_iter(text) {
        refs.push(LinearRef {
            workspace: String::new(), // From config
            id: cap[1].to_string(),
        });
    }
    
    refs
}

// cortex-integrations/jira/src/parser.rs

lazy_static! {
    static ref JIRA_URL: Regex = Regex::new(
        r"https://([^/]+)\.atlassian\.net/browse/([A-Z]+-\d+)"
    ).unwrap();
}

pub fn extract_jira_issues(text: &str) -> Vec<JiraRef> {
    JIRA_URL.captures_iter(text)
        .map(|cap| JiraRef {
            instance: cap[1].to_string(),
            key: cap[2].to_string(),
        })
        .collect()
}
```

### 5. Types

```rust
// cortex-integrations/linear/src/types.rs

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LinearIssue {
    pub id: String,
    pub identifier: String,
    pub title: String,
    pub description: Option<String>,
    pub state: IssueState,
    pub assignee: Option<User>,
    pub labels: Vec<Label>,
    pub priority: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl LinearIssue {
    /// Formate pour injection dans le contexte
    pub fn to_context(&self) -> String {
        format!(
            "# {} - {}\n\n**Status:** {}\n**Assignee:** {}\n**Priority:** {}\n\n## Description\n\n{}",
            self.identifier,
            self.title,
            self.state.name,
            self.assignee.as_ref().map(|a| a.name.as_str()).unwrap_or("Unassigned"),
            self.priority,
            self.description.as_deref().unwrap_or("No description"),
        )
    }
}

// cortex-integrations/jira/src/types.rs

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JiraIssue {
    pub key: String,
    pub summary: String,
    pub description: Option<String>,
    pub status: Status,
    pub assignee: Option<User>,
    pub labels: Vec<String>,
    pub priority: Option<Priority>,
    pub issue_type: IssueType,
}

impl JiraIssue {
    pub fn to_context(&self) -> String {
        format!(
            "# {} - {}\n\n**Type:** {}\n**Status:** {}\n**Assignee:** {}\n**Priority:** {}\n\n## Description\n\n{}",
            self.key,
            self.summary,
            self.issue_type.name,
            self.status.name,
            self.assignee.as_ref().map(|a| a.display_name.as_str()).unwrap_or("Unassigned"),
            self.priority.as_ref().map(|p| p.name.as_str()).unwrap_or("None"),
            self.description.as_deref().unwrap_or("No description"),
        )
    }
}
```

### 6. Integration Hook

```rust
// cortex-core/src/context/enrichment.rs

use cortex_linear::LinearClient;
use cortex_jira::JiraClient;

pub struct ContextEnricher {
    linear: Option<LinearClient>,
    jira: Option<JiraClient>,
}

impl ContextEnricher {
    /// Enrichit le prompt avec le contexte des tickets
    pub async fn enrich(&self, prompt: &str) -> String {
        let mut enriched = prompt.to_string();
        let mut context_blocks = Vec::new();
        
        // Linear issues
        if let Some(linear) = &self.linear {
            for issue_ref in extract_linear_issues(prompt) {
                if let Ok(issue) = linear.get_issue(&issue_ref.id).await {
                    context_blocks.push(issue.to_context());
                }
            }
        }
        
        // Jira issues
        if let Some(jira) = &self.jira {
            for issue_ref in extract_jira_issues(prompt) {
                if let Ok(issue) = jira.get_issue(&issue_ref.key).await {
                    context_blocks.push(issue.to_context());
                }
            }
        }
        
        if !context_blocks.is_empty() {
            enriched = format!(
                "{}\n\n---\n\n## Referenced Tickets\n\n{}",
                prompt,
                context_blocks.join("\n\n---\n\n")
            );
        }
        
        enriched
    }
}
```

## Tests Requis

```rust
#[cfg(test)]
mod tests {
    #[test]
    fn test_linear_url_parsing() {
        let text = "Check https://linear.app/myteam/issue/ABC-123";
        let refs = extract_linear_issues(text);
        assert_eq!(refs.len(), 1);
        assert_eq!(refs[0].id, "ABC-123");
    }
    
    #[test]
    fn test_jira_url_parsing() {
        let text = "See https://mycompany.atlassian.net/browse/PROJ-456";
        let refs = extract_jira_issues(text);
        assert_eq!(refs.len(), 1);
        assert_eq!(refs[0].key, "PROJ-456");
    }
    
    #[test]
    fn test_issue_to_context() {
        let issue = LinearIssue {
            identifier: "ABC-123".into(),
            title: "Fix bug".into(),
            description: Some("Description here".into()),
            // ...
        };
        let context = issue.to_context();
        assert!(context.contains("ABC-123"));
        assert!(context.contains("Fix bug"));
    }
}
```

## Configuration

```toml
# ~/.cortex/config.toml

[integrations.linear]
api_key = "lin_api_xxx"
default_workspace = "myteam"

[integrations.jira]
instance = "mycompany"
email = "user@example.com"
api_token = "xxx"
```

## Critères de Succès

- [ ] URLs Linear détectées et contexte injecté
- [ ] URLs Jira détectées et contexte injecté
- [ ] Actions: commentaires, status updates
- [ ] Configuration via config.toml
- [ ] Tests passent

## Estimation

| Tâche | Durée |
|-------|-------|
| Linear client | 1.5 jours |
| Jira client | 1.5 jours |
| URL parsers | 0.5 jour |
| Context enrichment | 1 jour |
| Tests et documentation | 1 jour |
| **Total** | **5.5 jours** |

---

*Agent autonome - Pas de dépendance externe*
