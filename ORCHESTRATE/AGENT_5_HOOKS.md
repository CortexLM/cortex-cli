# AGENT_5: Hooks System Extension

## Mission

Étendre le système de hooks existant avec de nouveaux événements, support async, et hooks basés sur des prompts LLM, inspiré de Claude Code.

## Contexte

**Source de référence:** AMELIORATIONS.md Sections 8.1.1, 12.1.1, 12.1.2, 21.1.2  
**Priorité:** 🟠 Important  
**Effort estimé:** 3-4 jours développeur  
**Dépendances internes:** cortex-hooks/ (existant)

## État Actuel dans cortex-cli

Le crate `cortex-hooks/` existe avec:
- ✅ HookExecutor pour exécuter des commandes shell
- ✅ HookConfig pour la configuration
- ✅ HookType enum (PreToolUse, PostToolUse, etc.)
- ✅ Pattern matching pour fichiers
- ❌ Hooks asynchrones (async: true)
- ❌ Nouveaux événements (SessionStart, SessionEnd, SubagentStop, etc.)
- ❌ Hooks basés sur prompts LLM
- ❌ Événement PostToolUseFailure

## Objectifs Spécifiques

### 1. Étendre HookType

Modifier `cortex-hooks/src/hook.rs`:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum HookType {
    // Existants
    PreToolUse,
    PostToolUse,
    
    // Nouveaux événements
    PostToolUseFailure,  // Après échec d'un outil
    PermissionRequest,   // Demande de permission
    UserPromptSubmit,    // Soumission d'un prompt utilisateur
    Notification,        // Notifications système
    Stop,                // Fin de réponse de l'agent
    SubagentStart,       // Démarrage d'un subagent
    SubagentStop,        // Fin d'un subagent
    PreCompact,          // Avant compaction du contexte
    Setup,               // Initialisation (--init, --maintenance)
    SessionStart,        // Début de session
    SessionEnd,          // Fin de session
}

impl HookType {
    pub fn as_str(&self) -> &'static str {
        match self {
            HookType::PreToolUse => "PreToolUse",
            HookType::PostToolUse => "PostToolUse",
            HookType::PostToolUseFailure => "PostToolUseFailure",
            HookType::PermissionRequest => "PermissionRequest",
            HookType::UserPromptSubmit => "UserPromptSubmit",
            HookType::Notification => "Notification",
            HookType::Stop => "Stop",
            HookType::SubagentStart => "SubagentStart",
            HookType::SubagentStop => "SubagentStop",
            HookType::PreCompact => "PreCompact",
            HookType::Setup => "Setup",
            HookType::SessionStart => "SessionStart",
            HookType::SessionEnd => "SessionEnd",
        }
    }
    
    /// Indique si l'événement peut bloquer/modifier le flux
    pub fn is_blocking(&self) -> bool {
        matches!(self, 
            HookType::PreToolUse | 
            HookType::PermissionRequest |
            HookType::UserPromptSubmit
        )
    }
    
    /// Variables d'environnement disponibles pour ce type
    pub fn available_env_vars(&self) -> &'static [&'static str] {
        match self {
            HookType::PreToolUse | HookType::PostToolUse | HookType::PostToolUseFailure => {
                &["TOOL_NAME", "TOOL_ARGS", "TOOL_RESULT", "FILE_PATH"]
            }
            HookType::SubagentStart | HookType::SubagentStop => {
                &["AGENT_ID", "AGENT_NAME", "PARENT_AGENT_ID"]
            }
            HookType::SessionStart | HookType::SessionEnd => {
                &["SESSION_ID", "SESSION_START_TIME"]
            }
            HookType::Stop => {
                &["RESPONSE_LENGTH", "TOOLS_USED_COUNT"]
            }
            _ => &[],
        }
    }
}
```

### 2. Support Async Hooks

Étendre `cortex-hooks/src/hook.rs`:

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Hook {
    pub id: String,
    pub hook_type: HookType,
    pub command: Vec<String>,
    
    // Nouveaux champs
    #[serde(default)]
    pub async_execution: bool,  // Ne bloque pas l'exécution
    #[serde(default)]
    pub once: bool,  // S'exécute une seule fois par session
    #[serde(default)]
    pub timeout_secs: Option<u64>,
    #[serde(default)]
    pub pattern: Option<String>,
    #[serde(default)]
    pub env: HashMap<String, String>,
    #[serde(default)]
    pub cwd: Option<PathBuf>,
}

impl Hook {
    pub fn new(id: impl Into<String>, hook_type: HookType, command: Vec<String>) -> Self {
        Self {
            id: id.into(),
            hook_type,
            command,
            async_execution: false,
            once: false,
            timeout_secs: None,
            pattern: None,
            env: HashMap::new(),
            cwd: None,
        }
    }
    
    /// Configure le hook pour une exécution asynchrone
    pub fn async_exec(mut self) -> Self {
        self.async_execution = true;
        self
    }
    
    /// Configure le hook pour ne s'exécuter qu'une fois
    pub fn once(mut self) -> Self {
        self.once = true;
        self
    }
}
```

### 3. Executor Async

Modifier `cortex-hooks/src/executor.rs`:

```rust
use tokio::sync::Semaphore;

pub struct HookExecutor {
    timeout: Duration,
    max_concurrent: usize,
    semaphore: Arc<Semaphore>,
    executed_once: Arc<RwLock<HashSet<String>>>,
}

impl HookExecutor {
    pub fn new() -> Self {
        Self {
            timeout: Duration::from_secs(30),
            max_concurrent: 10,
            semaphore: Arc::new(Semaphore::new(10)),
            executed_once: Arc::new(RwLock::new(HashSet::new())),
        }
    }
    
    /// Exécute un hook (sync ou async selon configuration)
    pub async fn execute(&self, hook: &Hook, context: &HookContext) -> HookResult {
        // Vérifier si déjà exécuté (once)
        if hook.once {
            let executed = self.executed_once.read().await;
            if executed.contains(&hook.id) {
                return HookResult::skipped(&hook.id, "Already executed (once)");
            }
        }
        
        if hook.async_execution {
            self.execute_async(hook, context).await
        } else {
            self.execute_sync(hook, context).await
        }
    }
    
    /// Exécution asynchrone (fire-and-forget)
    async fn execute_async(&self, hook: &Hook, context: &HookContext) -> HookResult {
        let hook = hook.clone();
        let context = context.clone();
        let executed_once = self.executed_once.clone();
        let semaphore = self.semaphore.clone();
        let timeout = self.timeout;
        
        tokio::spawn(async move {
            let _permit = semaphore.acquire().await;
            let result = Self::run_command(&hook, &context, timeout).await;
            
            if hook.once {
                executed_once.write().await.insert(hook.id.clone());
            }
            
            if let Err(e) = &result {
                tracing::warn!("Async hook {} failed: {}", hook.id, e);
            }
        });
        
        // Retourne immédiatement sans attendre
        HookResult::async_started(&hook.id)
    }
    
    /// Exécution synchrone (bloquante)
    async fn execute_sync(&self, hook: &Hook, context: &HookContext) -> HookResult {
        let _permit = self.semaphore.acquire().await?;
        let timeout = hook.timeout_secs
            .map(Duration::from_secs)
            .unwrap_or(self.timeout);
        
        let start = Instant::now();
        let result = Self::run_command(hook, context, timeout).await;
        let duration_ms = start.elapsed().as_millis() as u64;
        
        if hook.once {
            self.executed_once.write().await.insert(hook.id.clone());
        }
        
        match result {
            Ok((stdout, stderr, exit_code)) => {
                HookResult::success(&hook.id, duration_ms)
                    .with_output(stdout, stderr)
                    .with_exit_code(exit_code)
            }
            Err(e) => HookResult::failure(&hook.id, e.to_string(), duration_ms),
        }
    }
    
    async fn run_command(
        hook: &Hook, 
        context: &HookContext,
        timeout: Duration,
    ) -> Result<(String, String, i32), HookError> {
        let command = hook.build_command(context);
        
        let mut cmd = tokio::process::Command::new(&command[0]);
        if command.len() > 1 {
            cmd.args(&command[1..]);
        }
        
        // Environnement
        for (k, v) in &hook.env {
            cmd.env(k, v);
        }
        for (k, v) in context.as_env() {
            cmd.env(k, v);
        }
        
        // Working directory
        if let Some(cwd) = &hook.cwd {
            cmd.current_dir(cwd);
        }
        
        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());
        
        let output = tokio::time::timeout(timeout, cmd.output())
            .await
            .map_err(|_| HookError::Timeout(timeout))?
            .map_err(HookError::Spawn)?;
        
        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        let exit_code = output.status.code().unwrap_or(-1);
        
        Ok((stdout, stderr, exit_code))
    }
}
```

### 4. Prompt-Based Hooks

Créer `cortex-hooks/src/prompt_hook.rs`:

```rust
//! Hooks basés sur des prompts LLM pour décisions contextuelles

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromptHook {
    pub id: String,
    pub hook_type: HookType,
    pub prompt: String,
    #[serde(default)]
    pub model: Option<String>,  // Par défaut: modèle rapide (haiku)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromptHookResponse {
    pub decision: PromptDecision,
    pub reason: String,
    pub modified_args: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PromptDecision {
    Allow,
    Deny,
    Modify,
    Continue,
}

impl PromptHook {
    pub fn new(id: impl Into<String>, hook_type: HookType, prompt: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            hook_type,
            prompt: prompt.into(),
            model: None,
        }
    }
    
    /// Construit le prompt complet avec le contexte
    pub fn build_prompt(&self, context: &HookContext) -> String {
        let mut prompt = self.prompt.clone();
        
        // Substitution des variables
        for (key, value) in context.as_env() {
            prompt = prompt.replace(&format!("${}", key), &value);
        }
        
        format!(
            "{}\n\nRespond with a JSON object:\n\
             {{\n  \"decision\": \"allow\" | \"deny\" | \"modify\" | \"continue\",\n  \
             \"reason\": \"explanation\"\n}}",
            prompt
        )
    }
}

pub struct PromptHookExecutor {
    /// Client LLM pour les évaluations
    llm_client: Arc<dyn LlmClient>,
    /// Modèle par défaut pour les évaluations (rapide)
    default_model: String,
}

impl PromptHookExecutor {
    pub fn new(llm_client: Arc<dyn LlmClient>) -> Self {
        Self {
            llm_client,
            default_model: "claude-3-haiku".to_string(),
        }
    }
    
    pub async fn execute(
        &self,
        hook: &PromptHook,
        context: &HookContext,
    ) -> Result<PromptHookResponse, HookError> {
        let prompt = hook.build_prompt(context);
        let model = hook.model.as_ref().unwrap_or(&self.default_model);
        
        let response = self.llm_client
            .complete(model, &prompt)
            .await
            .map_err(HookError::LlmError)?;
        
        // Parser la réponse JSON
        let parsed: PromptHookResponse = serde_json::from_str(&response)
            .map_err(|e| HookError::InvalidResponse(e.to_string()))?;
        
        Ok(parsed)
    }
}
```

### 5. Configuration Étendue

Modifier `cortex-hooks/src/config.rs`:

```rust
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HookConfig {
    /// Hooks par type d'événement
    #[serde(flatten)]
    pub hooks: HashMap<HookType, Vec<HookDefinition>>,
    
    /// Configuration globale
    #[serde(default)]
    pub settings: HookSettings,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HookSettings {
    /// Timeout par défaut (secondes)
    pub default_timeout_secs: Option<u64>,
    /// Nombre max de hooks concurrents
    pub max_concurrent: Option<usize>,
    /// Activer les hooks asynchrones
    pub allow_async: bool,
    /// Activer les hooks basés sur prompts
    pub allow_prompt_hooks: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum HookDefinition {
    /// Hook basé sur une commande shell
    Command(CommandHook),
    /// Hook basé sur un prompt LLM
    Prompt(PromptHookDef),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandHook {
    #[serde(default)]
    pub matcher: Option<String>,
    pub hooks: Vec<HookEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HookEntry {
    #[serde(rename = "type")]
    pub hook_type: HookEntryType,
    pub command: Option<String>,
    pub prompt: Option<String>,
    #[serde(default)]
    pub async_exec: bool,
    #[serde(default)]
    pub once: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HookEntryType {
    Command,
    Prompt,
}
```

### 6. Session Environment File

Créer `cortex-hooks/src/session_env.rs`:

```rust
//! Gestion des variables d'environnement persistantes par session

use std::path::PathBuf;
use std::collections::HashMap;
use tokio::fs;

pub struct SessionEnvFile {
    path: PathBuf,
    vars: HashMap<String, String>,
}

impl SessionEnvFile {
    pub async fn new(session_id: &str) -> Result<Self, std::io::Error> {
        let path = Self::env_file_path(session_id)?;
        
        // Créer le fichier si nécessaire
        if !path.exists() {
            fs::create_dir_all(path.parent().unwrap()).await?;
            fs::write(&path, "").await?;
        }
        
        Ok(Self {
            path,
            vars: HashMap::new(),
        })
    }
    
    fn env_file_path(session_id: &str) -> Result<PathBuf, std::io::Error> {
        let cache_dir = dirs::cache_dir()
            .ok_or_else(|| std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "Cache directory not found"
            ))?;
        
        Ok(cache_dir.join("cortex/sessions").join(session_id).join("env"))
    }
    
    /// Ajoute une variable (sera disponible pour les hooks suivants)
    pub async fn set(&mut self, key: &str, value: &str) -> Result<(), std::io::Error> {
        self.vars.insert(key.to_string(), value.to_string());
        self.persist().await
    }
    
    /// Charge les variables depuis le fichier
    pub async fn load(&mut self) -> Result<(), std::io::Error> {
        let content = fs::read_to_string(&self.path).await?;
        
        for line in content.lines() {
            if let Some((key, value)) = line.split_once('=') {
                if key.starts_with("export ") {
                    let key = key.trim_start_matches("export ");
                    self.vars.insert(key.to_string(), value.to_string());
                }
            }
        }
        
        Ok(())
    }
    
    /// Persiste les variables dans le fichier
    async fn persist(&self) -> Result<(), std::io::Error> {
        let content: String = self.vars.iter()
            .map(|(k, v)| format!("export {}={}\n", k, v))
            .collect();
        
        fs::write(&self.path, content).await
    }
    
    /// Récupère les variables pour injection dans les hooks
    pub fn as_env(&self) -> HashMap<String, String> {
        self.vars.clone()
    }
    
    pub fn path(&self) -> &Path {
        &self.path
    }
}
```

## Fichiers à Créer

```
cortex-hooks/src/
├── prompt_hook.rs
├── session_env.rs
```

## Fichiers à Modifier

1. `cortex-hooks/src/hook.rs` - Étendre HookType et Hook struct
2. `cortex-hooks/src/executor.rs` - Support async
3. `cortex-hooks/src/config.rs` - Configuration étendue
4. `cortex-hooks/src/lib.rs` - Exports

## Configuration JSON Example

```json
{
  "hooks": {
    "PostToolUse": [
      {
        "matcher": "Edit|Create",
        "hooks": [
          {
            "type": "command",
            "command": "npx prettier --write \"$FILE_PATH\"",
            "async": true
          }
        ]
      }
    ],
    "PreToolUse": [
      {
        "matcher": "Execute",
        "hooks": [
          {
            "type": "prompt",
            "prompt": "Evaluate if this command is safe to run: $TOOL_ARGS"
          }
        ]
      }
    ],
    "SessionStart": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "echo 'Session started' | logger",
            "async": true,
            "once": true
          }
        ]
      }
    ]
  }
}
```

## Tests Requis

```rust
#[cfg(test)]
mod tests {
    #[test]
    fn test_hook_type_blocking() {
        assert!(HookType::PreToolUse.is_blocking());
        assert!(!HookType::SessionStart.is_blocking());
    }
    
    #[tokio::test]
    async fn test_async_hook_execution() {
        let executor = HookExecutor::new();
        let hook = Hook::new("test", HookType::PostToolUse, vec!["echo", "test"])
            .async_exec();
        let context = HookContext::new();
        
        let result = executor.execute(&hook, &context).await;
        assert!(matches!(result.status, HookStatus::AsyncStarted));
    }
    
    #[tokio::test]
    async fn test_once_hook() {
        let executor = HookExecutor::new();
        let hook = Hook::new("once-test", HookType::SessionStart, vec!["echo", "once"])
            .once();
        let context = HookContext::new();
        
        // Première exécution
        let r1 = executor.execute(&hook, &context).await;
        assert!(r1.success);
        
        // Deuxième exécution - skipped
        let r2 = executor.execute(&hook, &context).await;
        assert!(matches!(r2.status, HookStatus::Skipped));
    }
    
    #[test]
    fn test_prompt_hook_build() {
        let hook = PromptHook::new(
            "safety-check",
            HookType::PreToolUse,
            "Is $TOOL_NAME with args $TOOL_ARGS safe?",
        );
        
        let mut context = HookContext::new();
        context.data.insert("TOOL_NAME".into(), "Execute".into());
        context.data.insert("TOOL_ARGS".into(), "rm -rf /".into());
        
        let prompt = hook.build_prompt(&context);
        assert!(prompt.contains("Execute"));
        assert!(prompt.contains("rm -rf /"));
    }
    
    #[tokio::test]
    async fn test_session_env_file() {
        let mut env = SessionEnvFile::new("test-session").await.unwrap();
        env.set("MY_VAR", "my_value").await.unwrap();
        
        let mut env2 = SessionEnvFile::new("test-session").await.unwrap();
        env2.load().await.unwrap();
        
        assert_eq!(env2.vars.get("MY_VAR"), Some(&"my_value".to_string()));
    }
}
```

## Sécurité

1. **Timeout obligatoire** - Tous les hooks ont un timeout max
2. **Semaphore** - Limite le nombre de hooks concurrents
3. **Prompt sanitization** - Échapper les inputs dans les prompts LLM
4. **Pas d'escalade** - Les hooks ne peuvent pas modifier les permissions

## Ce Qu'il Ne Faut PAS Faire

1. ❌ Permettre des hooks sans timeout
2. ❌ Exécuter un nombre illimité de hooks concurrents
3. ❌ Faire confiance aux réponses des prompt hooks sans validation
4. ❌ Persister des secrets dans les env files
5. ❌ Ignorer les erreurs des hooks async (au moins logger)

## Critères de Succès

- [ ] Tous les nouveaux HookType fonctionnent
- [ ] Hooks async s'exécutent sans bloquer
- [ ] Option `once` respectée
- [ ] Prompt hooks évaluent correctement
- [ ] Session env file fonctionne
- [ ] Tests passent
- [ ] Pas de regression sur les hooks existants

## Estimation

| Tâche | Durée |
|-------|-------|
| Étendre HookType | 0.5 jour |
| Support async | 1 jour |
| Prompt hooks | 1 jour |
| Session env | 0.5 jour |
| Tests | 1 jour |
| **Total** | **4 jours** |

---

*Agent autonome - Pas de dépendance externe*
