# AGENT_4: Slack Integration

## Mission

Implémenter une intégration native avec Slack permettant d'interagir avec Cortex directement dans les channels Slack.

## Contexte

**Priorité:** 🔴 Critique  
**Effort estimé:** 6-8 jours développeur  
**Présent dans:** Droid, Codex

## État Actuel dans cortex-cli

### Ce qui existe déjà ✅

- `cortex-app-server/` - Infrastructure serveur
- API HTTP pour les opérations

### Ce qui manque ❌

- Slack Bot avec événements
- Mentions @cortex dans channels
- Réponses contextuelles
- Configuration OAuth

## Objectifs Spécifiques

### 1. Structure du Module

```
cortex-integrations/
└── slack/
    ├── Cargo.toml
    ├── src/
    │   ├── lib.rs
    │   ├── bot.rs           # Slack bot principal
    │   ├── events.rs        # Event handlers
    │   ├── commands.rs      # Slash commands
    │   ├── oauth.rs         # OAuth flow
    │   ├── messages.rs      # Message formatting
    │   └── config.rs        # Configuration
```

### 2. Slack Bot Core

```rust
// cortex-integrations/slack/src/bot.rs

use slack_morphism::prelude::*;

pub struct CortexSlackBot {
    client: SlackClient<SlackClientHyperHttpsConnector>,
    config: SlackConfig,
    agent_manager: Arc<AgentManager>,
}

impl CortexSlackBot {
    pub fn new(config: SlackConfig, agent_manager: Arc<AgentManager>) -> Self {
        let client = SlackClient::new(SlackClientHyperConnector::new().unwrap());
        Self { client, config, agent_manager }
    }
    
    /// Démarre le bot
    pub async fn start(&self) -> Result<()> {
        let socket_mode = SlackClientSocketModeListener::new(
            &self.config.app_token,
        );
        
        socket_mode
            .on(SlackSocketModeEvent::Event(SlackEventCallback::Message(handler)))
            .on(SlackSocketModeEvent::Event(SlackEventCallback::AppMention(mention_handler)))
            .on(SlackSocketModeEvent::Command(command_handler))
            .listen()
            .await
    }
}
```

### 3. Event Handlers

```rust
// cortex-integrations/slack/src/events.rs

/// Gère les mentions @cortex
pub async fn handle_app_mention(
    bot: &CortexSlackBot,
    event: SlackAppMentionEvent,
) -> Result<()> {
    let channel = event.channel;
    let user = event.user;
    let text = event.text;
    
    // Extraire le prompt (sans la mention)
    let prompt = extract_prompt(&text)?;
    
    // Envoyer un accusé de réception
    bot.send_message(&channel, "🔄 Processing...").await?;
    
    // Exécuter l'agent
    let result = bot.agent_manager
        .run_with_context(AgentContext {
            prompt,
            user_id: user.clone(),
            channel_id: channel.clone(),
            thread_ts: event.thread_ts,
        })
        .await?;
    
    // Répondre dans le thread
    bot.send_reply(&channel, &event.ts, &format_response(&result)).await?;
    
    Ok(())
}

/// Gère les messages directs
pub async fn handle_direct_message(
    bot: &CortexSlackBot,
    event: SlackMessageEvent,
) -> Result<()> {
    // Vérifier que c'est un DM
    if !event.channel.starts_with("D") {
        return Ok(());
    }
    
    let prompt = &event.text;
    let result = bot.agent_manager.run(prompt).await?;
    
    bot.send_message(&event.channel, &format_response(&result)).await?;
    
    Ok(())
}
```

### 4. Slash Commands

```rust
// cortex-integrations/slack/src/commands.rs

/// /cortex <prompt> - Exécute un prompt
pub async fn handle_cortex_command(
    bot: &CortexSlackBot,
    command: SlackCommandEvent,
) -> SlackCommandEventResponse {
    let prompt = &command.text;
    
    // Réponse immédiate (Slack timeout 3s)
    let ack = SlackCommandEventResponse::new()
        .with_text("🔄 Working on it...")
        .with_response_type(ResponseType::InChannel);
    
    // Exécuter en background
    let bot = bot.clone();
    let response_url = command.response_url.clone();
    tokio::spawn(async move {
        let result = bot.agent_manager.run(prompt).await;
        
        // Envoyer la réponse delayed
        bot.send_delayed_response(&response_url, &format_response(&result)).await;
    });
    
    ack
}

/// /cortex-review <pr-url> - Review une PR
pub async fn handle_review_command(
    bot: &CortexSlackBot,
    command: SlackCommandEvent,
) -> SlackCommandEventResponse {
    let pr_url = &command.text;
    
    let ack = SlackCommandEventResponse::new()
        .with_text(format!("📝 Reviewing PR: {}", pr_url));
    
    tokio::spawn(async move {
        let result = bot.agent_manager
            .run(&format!("/review {}", pr_url))
            .await;
        
        bot.send_delayed_response(&command.response_url, &format_review(&result)).await;
    });
    
    ack
}
```

### 5. Message Formatting

```rust
// cortex-integrations/slack/src/messages.rs

use slack_morphism::prelude::*;

/// Formate une réponse pour Slack
pub fn format_response(result: &AgentResult) -> SlackMessageContent {
    let mut blocks = vec![];
    
    // Header
    blocks.push(SlackBlock::Header(SlackHeaderBlock::new(
        "🤖 Cortex Response".into()
    )));
    
    // Content
    blocks.push(SlackBlock::Section(SlackSectionBlock::new()
        .with_text(markdown_to_mrkdwn(&result.content))
    ));
    
    // Tool calls (si présents)
    if !result.tool_calls.is_empty() {
        blocks.push(SlackBlock::Divider(SlackDividerBlock::new()));
        blocks.push(SlackBlock::Context(SlackContextBlock::new(vec![
            SlackContextBlockElement::Plain(format!(
                "🔧 Used {} tools",
                result.tool_calls.len()
            ).into())
        ])));
    }
    
    // Usage
    blocks.push(SlackBlock::Context(SlackContextBlock::new(vec![
        SlackContextBlockElement::Plain(format!(
            "📊 {} tokens",
            result.usage.total_tokens
        ).into())
    ])));
    
    SlackMessageContent::new().with_blocks(blocks)
}

/// Convertit Markdown en mrkdwn Slack
fn markdown_to_mrkdwn(md: &str) -> String {
    md.replace("**", "*")
      .replace("__", "_")
      .replace("```", "```\n")
}
```

### 6. OAuth Flow

```rust
// cortex-integrations/slack/src/oauth.rs

use axum::{Router, routing::get};

pub fn oauth_routes() -> Router {
    Router::new()
        .route("/slack/oauth/authorize", get(authorize))
        .route("/slack/oauth/callback", get(callback))
}

async fn authorize() -> impl IntoResponse {
    let url = format!(
        "https://slack.com/oauth/v2/authorize?client_id={}&scope={}&redirect_uri={}",
        env::var("SLACK_CLIENT_ID").unwrap(),
        REQUIRED_SCOPES.join(","),
        env::var("SLACK_REDIRECT_URI").unwrap(),
    );
    Redirect::to(&url)
}

async fn callback(Query(params): Query<OAuthParams>) -> impl IntoResponse {
    let token_response = exchange_code(&params.code).await?;
    
    // Stocker le token
    store_team_token(
        &token_response.team.id,
        &token_response.access_token,
    ).await?;
    
    Html("<h1>✅ Cortex installed successfully!</h1>")
}

const REQUIRED_SCOPES: &[&str] = &[
    "app_mentions:read",
    "channels:history",
    "chat:write",
    "commands",
    "im:history",
    "im:write",
];
```

### 7. Configuration

```rust
// cortex-integrations/slack/src/config.rs

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlackConfig {
    pub bot_token: String,
    pub app_token: String,
    pub signing_secret: String,
    pub client_id: Option<String>,
    pub client_secret: Option<String>,
}

impl SlackConfig {
    pub fn from_env() -> Result<Self> {
        Ok(Self {
            bot_token: env::var("SLACK_BOT_TOKEN")?,
            app_token: env::var("SLACK_APP_TOKEN")?,
            signing_secret: env::var("SLACK_SIGNING_SECRET")?,
            client_id: env::var("SLACK_CLIENT_ID").ok(),
            client_secret: env::var("SLACK_CLIENT_SECRET").ok(),
        })
    }
}
```

## Fichiers à Créer

```
cortex-integrations/
└── slack/
    ├── Cargo.toml
    ├── src/
    │   ├── lib.rs
    │   ├── bot.rs
    │   ├── events.rs
    │   ├── commands.rs
    │   ├── oauth.rs
    │   ├── messages.rs
    │   └── config.rs
```

## Dépendances Cargo.toml

```toml
[package]
name = "cortex-slack"
version = "0.1.0"

[dependencies]
slack-morphism = "2.0"
tokio = { version = "1.0", features = ["full"] }
axum = "0.7"
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
tracing = "0.1"
```

## Tests Requis

```rust
#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn test_extract_prompt() {
        let text = "<@U123> review this PR";
        let prompt = extract_prompt(text);
        assert_eq!(prompt, "review this PR");
    }
    
    #[test]
    fn test_markdown_to_mrkdwn() {
        let md = "**bold** and __italic__";
        let mrkdwn = markdown_to_mrkdwn(md);
        assert_eq!(mrkdwn, "*bold* and _italic_");
    }
    
    #[tokio::test]
    async fn test_message_formatting() {
        let result = AgentResult {
            content: "Test response".into(),
            tool_calls: vec![],
            usage: Usage { total_tokens: 100 },
        };
        let message = format_response(&result);
        assert!(!message.blocks.is_empty());
    }
}
```

## Configuration Slack App

### Manifest (app manifest.yaml)

```yaml
display_information:
  name: Cortex
  description: AI coding assistant
  background_color: "#4A154B"

features:
  bot_user:
    display_name: Cortex
    always_online: true
  slash_commands:
    - command: /cortex
      description: Run a Cortex prompt
      usage_hint: "[prompt]"
    - command: /cortex-review
      description: Review a PR
      usage_hint: "[pr-url]"

oauth_config:
  scopes:
    bot:
      - app_mentions:read
      - channels:history
      - chat:write
      - commands
      - im:history
      - im:write

settings:
  event_subscriptions:
    bot_events:
      - app_mention
      - message.im
  socket_mode_enabled: true
```

## Critères de Succès

- [ ] Bot répond aux mentions @cortex
- [ ] Slash commands fonctionnent
- [ ] Messages formatés correctement
- [ ] OAuth flow complet
- [ ] Réponses dans les threads
- [ ] Tests passent

## Estimation

| Tâche | Durée |
|-------|-------|
| Structure et config | 1 jour |
| Event handlers | 2 jours |
| Slash commands | 1.5 jours |
| Message formatting | 1 jour |
| OAuth flow | 1.5 jours |
| Tests et documentation | 1 jour |
| **Total** | **8 jours** |

---

*Agent autonome - Pas de dépendance externe*
