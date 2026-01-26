# Core Engine: Fonctionnalites Manquantes

## Fonctionnalites Presentes dans Codex mais ABSENTES dans Cortex

### Critique

| Fonctionnalite | Description | Fichier Codex | Impact |
|---------------|-------------|---------------|--------|
| **ExecPolicy System** | Politique d'approbation basee sur regles `.rules` | `exec_policy.rs` (1284 lignes) | Securite |
| **ThreadManager** | Gestion multi-thread/conversation avec broadcasting | `thread_manager.rs` | Architecture |
| **Unified Exec (ConPTY)** | Terminal PTY avec allocation ConPTY | `unified_exec/` | Windows support |
| **Remote Compaction** | Compaction cote serveur via API | `compact_remote.rs` | Performance |
| **Agent Control** | `AgentControl`, `AgentStatus`, agents hierarchiques | `agent/` | Multi-agent |

### Haute Priorite

| Fonctionnalite | Description | Fichier Codex |
|---------------|-------------|---------------|
| **Collaboration Modes** | `wait_for_input`, modes collaboratifs | `collab.rs` (42KB) |
| **MCP Resources** | Templates de ressources, lecture MCP | `handlers/mcp_resource.rs` (25KB) |
| **Request User Input** | Outil pour questions mid-turn | `handlers/request_user_input.rs` |
| **Models Manager** | Listing modeles, presets, providers | `models_manager/` |
| **Turn Diff Tracker** | Tracking changements fichiers par turn | `turn_diff_tracker.rs` (31KB) |
| **Shell Snapshot** | Capture/restore etat shell | `shell_snapshot.rs` (25KB) |
| **Environment Context** | Info riche OS/shell/user | `environment_context.rs` |
| **Connectors** | Integrations services externes | `connectors.rs` |

### Moyenne Priorite

| Fonctionnalite | Description |
|---------------|-------------|
| **User Notification** | Systeme d'alertes utilisateur |
| **Codex Apps MCP** | `codex_apps_mcp` server pour ChatGPT |
| **Test Sync Tool** | Utilitaire synchronisation tests |
| **Plan Tool (different)** | Implementation differente |

## Differences d'Implementation Importantes

### Architecture Session

| Aspect | Cortex | Codex |
|--------|--------|-------|
| Orchestrateur principal | `Session` (1800 lignes) | `Codex` (5000+ lignes) |
| Channels | `async_channel` (unbounded) | `async_channel` + `watch` |
| Cancellation | `AtomicBool` flag | `CancellationToken` (tokio-util) |
| Fork/Resume | Methodes directes | Via `ThreadManager` |

### Execution d'Outils

| Aspect | Cortex | Codex |
|--------|--------|-------|
| Shell tool | Local shell simple | Unified exec avec ConPTY |
| Approval flow | In-session pending | `ExecPolicyManager` avec rules |
| Streaming output | `ToolOutputChunk` enum | `StdoutStream` |
| Parallel execution | Sequential en boucle | `ToolCallRuntime` parallel |

### Authentification

| Aspect | Cortex | Codex |
|--------|--------|-------|
| Storage | OS keyring + encrypted file | `AuthDotJson` + storage backend |
| Token refresh | Manuel | Auto-refresh avec intervalle |
| ChatGPT auth | Partiel | Full `AuthMode::ChatGPT` |
| API key handling | `SecureApiKey` avec zeroization | Plain string avec masking |

## Recommandations d'Implementation

### 1. ExecPolicy System
```rust
// Ajouter cortex-execpolicy/src/rules.rs
pub struct PrefixRule {
    pub pattern: PrefixPattern,
    pub decision: Decision,  // Allow | Deny | Ask
    pub justification: Option<String>,
}
```

### 2. ThreadManager
```rust
// Ajouter cortex-engine/src/thread_manager.rs
pub struct ThreadManager {
    threads: RwLock<HashMap<ThreadId, Arc<Thread>>>,
    created_tx: broadcast::Sender<ThreadId>,
}
```

### 3. Unified Exec
- Porter `codex-rs/core/src/unified_exec/` vers Cortex
- Implementer ConPTY pour Windows
- Ajouter `spawn_pty_process()`
