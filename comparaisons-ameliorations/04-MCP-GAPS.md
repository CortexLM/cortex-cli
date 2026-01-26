# MCP: Fonctionnalites Manquantes

## Comparaison des Versions Protocol

| Aspect | Cortex | Codex |
|--------|--------|-------|
| **Version** | 2024-11-05 | **2025-06-18** (plus recent) |
| **Elicitation** | ❌ | ✅ |
| **Completions** | ❌ | ✅ |
| **AudioContent** | ❌ | ✅ |
| **ToolAnnotations** | ❌ | ✅ |
| **Tool OutputSchema** | ❌ | ✅ |

## Fonctionnalites Manquantes

### 1. OAuth 2.0 pour MCP Servers ❌ CRITIQUE
**Codex a**:
- `OAuthCredentialsStoreMode` (Auto/File/Keyring)
- Token storage securise (keyring OS)
- Token refresh automatique avant expiration
- Fallback vers fichier si keyring indisponible
- Support Device Code et PKCE

**Implementation requise**:
```rust
// cortex-mcp-client/src/oauth.rs
pub enum OAuthCredentialsStoreMode {
    Auto,
    File,
    Keyring,
}

pub struct OAuthManager {
    store_mode: OAuthCredentialsStoreMode,
    tokens: RwLock<HashMap<ServerId, OAuthTokens>>,
}

impl OAuthManager {
    pub async fn get_token(&self, server_id: &ServerId) -> Result<String> {
        let tokens = self.tokens.read().await;
        if let Some(t) = tokens.get(server_id) {
            if t.is_expired() {
                self.refresh_token(server_id).await?;
            }
            return Ok(t.access_token.clone());
        }
        Err(OAuthError::NotAuthenticated)
    }
}
```

### 2. Outils "cortex" et "cortex-reply" ❌
**Codex expose**:
- `codex` - Lance une session Codex complete
- `codex-reply` - Continue une conversation existante

**Implementation requise**:
```rust
// cortex-mcp-server/src/tools.rs
pub fn cortex_tool() -> Tool {
    Tool {
        name: "cortex".into(),
        description: Some("Start a Cortex agent session".into()),
        input_schema: json!({
            "type": "object",
            "properties": {
                "prompt": { "type": "string" },
                "model": { "type": "string" },
                "approval_policy": { "enum": ["never", "on-request", "on-failure", "untrusted"] },
                "sandbox_mode": { "enum": ["read-only", "workspace-write", "danger-full-access"] }
            },
            "required": ["prompt"]
        }),
    }
}

pub fn cortex_reply_tool() -> Tool {
    Tool {
        name: "cortex-reply".into(),
        description: Some("Continue an existing Cortex session".into()),
        input_schema: json!({
            "type": "object",
            "properties": {
                "session_id": { "type": "string" },
                "reply": { "type": "string" }
            },
            "required": ["session_id", "reply"]
        }),
    }
}
```

### 3. Elicitation (Approbations Interactives) ❌
**Codex a**:
- `ExecApprovalElicitRequestParams` - Approbation shell
- `PatchApprovalElicitRequestParams` - Approbation patches
- `SendElicitation` callback pour UI

**Implementation requise**:
```rust
// cortex-mcp-types/src/elicitation.rs
#[derive(Serialize, Deserialize)]
pub struct ExecApprovalElicitParams {
    pub command: Vec<String>,
    pub cwd: String,
    pub env: HashMap<String, String>,
    pub sandbox_mode: String,
}

#[derive(Serialize, Deserialize)]
pub struct PatchApprovalElicitParams {
    pub file_path: String,
    pub diff: String,
    pub operation: String,  // create | modify | delete
}
```

### 4. Protocol Version 2025-06-18 ❌
**Nouvelles fonctionnalites a ajouter**:

```rust
// AudioContent
#[derive(Serialize, Deserialize)]
pub struct AudioContent {
    #[serde(rename = "type")]
    pub content_type: String,  // "audio"
    pub data: String,          // base64
    pub mime_type: String,     // audio/wav, audio/mp3, etc.
}

// ToolAnnotations
#[derive(Serialize, Deserialize)]
pub struct ToolAnnotations {
    pub read_only_hint: Option<bool>,
    pub destructive_hint: Option<bool>,
    pub idempotent_hint: Option<bool>,
    pub open_world_hint: Option<bool>,
}

// Tool with OutputSchema
#[derive(Serialize, Deserialize)]
pub struct Tool {
    pub name: String,
    pub description: Option<String>,
    pub input_schema: Value,
    pub output_schema: Option<Value>,  // NEW
    pub annotations: Option<ToolAnnotations>,  // NEW
}
```

## Fonctionnalites Communes (OK)

| Feature | Cortex | Codex |
|---------|--------|-------|
| JSON-RPC 2.0 | ✅ | ✅ |
| Transport Stdio | ✅ | ✅ |
| Transport HTTP | ✅ | ✅ |
| Tools | ✅ | ✅ |
| Resources | ✅ | ✅ |
| Prompts | ✅ | ✅ |
| Logging | ✅ | ✅ |
| Pagination | ✅ | ✅ |
| Cancellation | ✅ | ✅ |
| Progress | ✅ | ✅ |

## Priorite d'Implementation

| Tache | Priorite | Effort |
|-------|----------|--------|
| OAuth 2.0 pour MCP | **CRITIQUE** | Moyen |
| Outils cortex/cortex-reply | **HAUTE** | Faible |
| Elicitation | **HAUTE** | Moyen |
| Protocol 2025-06-18 | Moyenne | Faible |
| ToolAnnotations | Basse | Faible |
