# Analyse du Problème de l'Outil Task

## Résumé

L'outil `Task` ne fonctionne pas correctement car il y a une **incompatibilité majeure entre la définition de l'API de l'outil Task et son implémentation dans le TUI**. L'agent LLM envoie des paramètres avec un format différent de celui attendu par le handler dans le TUI.

## Problème Principal: Incompatibilité de Paramètres

### 1. Définition de l'outil Task (`cortex-engine/src/tools/handlers/task.rs`)

L'outil Task est défini avec les paramètres suivants:

```json
{
  "agent": "string (required) - Nom de l'agent personnalisé",
  "task": "string (required) - Description de la tâche",
  "context": "string (optional) - Contexte additionnel",
  "await_result": "boolean (optional) - Attendre le résultat"
}
```

Exemple d'appel attendu:
```json
{
  "agent": "code-reviewer",
  "task": "Review the authentication module"
}
```

### 2. Implémentation dans le TUI (`cortex-tui/src/runner/event_loop.rs`)

La méthode `spawn_subagent` attend un format **complètement différent**:

```rust
// Parse args: { description, prompt, subagent_type, session_id? }
let description = args.get("description")...;
let prompt = args.get("prompt")...;  // REQUIRED!
let subagent_type = args.get("subagent_type")...;
```

Le handler attend:
```json
{
  "description": "string (optional) - Description de la tâche",
  "prompt": "string (required) - Instructions détaillées",
  "subagent_type": "string (optional) - Type de sous-agent"
}
```

### 3. Conséquence

Quand le LLM appelle l'outil Task avec les paramètres documentés (`agent`, `task`), la méthode `spawn_subagent`:
1. Ne trouve pas le paramètre `prompt` car il s'appelle `task` dans la définition
2. Retourne immédiatement avec l'erreur: "Task tool requires a 'prompt' parameter."

## Flux d'Exécution Détaillé

```
┌─────────────────────────────────────────────────────────────────────┐
│ 1. LLM appelle l'outil Task                                         │
│    { "agent": "reviewer", "task": "Review code" }                   │
└─────────────────────────────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────────┐
│ 2. StreamEvent::ToolCall reçu dans handle_stream_event()            │
│    Route vers spawn_subagent(tool_call_id, args)                    │
└─────────────────────────────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────────┐
│ 3. spawn_subagent cherche args.get("prompt")                        │
│    → Retourne "" (car le param s'appelle "task", pas "prompt")      │
│    → prompt.is_empty() → true                                       │
└─────────────────────────────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────────┐
│ 4. Échec: "Task tool requires a 'prompt' parameter."                │
│    L'outil ne s'exécute jamais vraiment                             │
└─────────────────────────────────────────────────────────────────────┘
```

## Autres Problèmes Identifiés

### 1. Deux Implémentations Concurrentes

Il existe **deux implémentations** de l'outil Task:

1. **SimpleTaskHandler** (`cortex-engine/src/tools/handlers/task.rs`)
   - Utilisé par le `ToolRegistry` standard
   - Attend `agent` et `task`
   - Ne fait pas de véritable exécution (stub qui retourne juste un message)

2. **spawn_subagent** (`cortex-tui/src/runner/event_loop.rs`)
   - Utilisé par le TUI pour l'exécution réelle
   - Attend `description`, `prompt`, `subagent_type`
   - Implémente la vraie logique d'exécution avec boucle agentique

### 2. UnifiedToolExecutor Non Utilisé

Le `UnifiedToolExecutor` (`cortex-engine/src/tools/unified_executor.rs`) a été créé pour unifier l'exécution des outils Task et Batch, mais:
- Il utilise une **troisième API** avec `description`, `prompt`, `subagent_type`
- Il ne semble pas être utilisé par le TUI pour l'exécution de Task
- Le TUI court-circuite et utilise `spawn_subagent` directement

### 3. Mapping de Paramètres Absent

Il n'y a pas de logique de mapping entre:
- Les paramètres de l'API (`agent`, `task`, `context`)
- Les paramètres internes (`description`, `prompt`, `subagent_type`)

## Solutions Recommandées

### Option A: Corriger spawn_subagent (Recommandé)

Modifier `spawn_subagent` pour accepter les paramètres de l'API documentée:

```rust
fn spawn_subagent(&mut self, tool_call_id: String, args: serde_json::Value) {
    // Support both API formats for backward compatibility
    let agent = args.get("agent").and_then(|v| v.as_str());
    let task = args.get("task").and_then(|v| v.as_str());
    
    // Map from API format to internal format
    let description = args
        .get("description")
        .and_then(|v| v.as_str())
        .or(agent)  // Fallback: use agent name as description
        .unwrap_or("Subagent task")
        .to_string();
    
    let prompt = args
        .get("prompt")
        .and_then(|v| v.as_str())
        .or(task)  // Fallback: use task as prompt
        .unwrap_or("")
        .to_string();
    
    let subagent_type = args
        .get("subagent_type")
        .and_then(|v| v.as_str())
        .or(agent)  // Fallback: use agent name as type
        .unwrap_or("default")
        .to_string();
    
    // Rest of the implementation...
}
```

### Option B: Aligner la Définition de l'API

Modifier la définition de l'outil Task dans `task.rs` pour utiliser les paramètres attendus par `spawn_subagent`:

```rust
fn parameters() -> Value {
    json!({
        "type": "object",
        "properties": {
            "description": { "type": "string", "description": "Short description of the task" },
            "prompt": { "type": "string", "description": "Detailed instructions for the subagent" },
            "subagent_type": { "type": "string", "description": "Type of subagent: code, research, etc." }
        },
        "required": ["prompt"]
    })
}
```

### Option C: Utiliser UnifiedToolExecutor

Refactoriser le TUI pour utiliser `UnifiedToolExecutor` au lieu de `spawn_subagent`:

```rust
// Dans event_loop.rs, au lieu de:
if tool_name == "Task" || tool_name == "task" {
    self.spawn_subagent(tool_call_id, args);
    return;
}

// Utiliser:
if let Some(executor) = &self.unified_executor {
    let result = executor.execute(&tool_name, args, context).await;
    // Handle result...
}
```

## Recommandation Finale

**Option A** est la meilleure solution car elle:
1. Maintient la rétrocompatibilité avec les deux formats
2. Ne nécessite pas de changement dans la documentation de l'API
3. Est la modification la plus localisée et la moins risquée
4. Permet aux agents de continuer à utiliser le format documenté

## Fichiers à Modifier

1. `cortex-tui/src/runner/event_loop.rs` - `spawn_subagent()`
2. Optionnel: `cortex-engine/src/tools/handlers/task.rs` - Ajouter un mapping explicite

## Tests à Ajouter

```rust
#[test]
fn test_spawn_subagent_api_format() {
    // Test with documented API format
    let args = json!({
        "agent": "code-reviewer",
        "task": "Review the code"
    });
    // Should work and map to internal format
}

#[test]
fn test_spawn_subagent_internal_format() {
    // Test with internal format (backward compat)
    let args = json!({
        "description": "Code review",
        "prompt": "Review the code",
        "subagent_type": "reviewer"
    });
    // Should also work
}
```
