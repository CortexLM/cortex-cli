# RECOMMANDATIONS - Fonctionnalités Codex à Intégrer dans Cortex-CLI

Ce document analyse en détail les fonctionnalités d'OpenAI Codex qui pourraient enrichir cortex-cli. Il fournit une documentation technique complète des implémentations existantes de Codex et des recommandations de portage.

---

## Table des Matières

1. [Vue d'Ensemble](#1-vue-densemble)
2. [Fonctionnalités Critiques Manquantes](#2-fonctionnalités-critiques-manquantes)
3. [Système de Collaboration Multi-Agents](#3-système-de-collaboration-multi-agents)
4. [Intégrations Modèles Locaux (OSS)](#4-intégrations-modèles-locaux-oss)
5. [Sandbox macOS (Seatbelt)](#5-sandbox-macos-seatbelt)
6. [Network Proxy](#6-network-proxy)
7. [Shell Snapshot System](#7-shell-snapshot-system)
8. [ThreadManager et Gestion des Sessions](#8-threadmanager-et-gestion-des-sessions)
9. [Ghost Snapshot (Undo)](#9-ghost-snapshot-undo)
10. [Fonctionnalités TUI Avancées](#10-fonctionnalités-tui-avancées)
11. [Priorités d'Implémentation](#11-priorités-dimplémentation)
12. [Architecture Technique Détaillée](#12-architecture-technique-détaillée)

---

## 1. Vue d'Ensemble

### 1.1 Comparaison Structurelle

| Aspect | OpenAI Codex | Cortex-CLI |
|--------|--------------|------------|
| **Langage** | Rust (codex-rs) | Rust |
| **TUI** | Ratatui (215KB+ chatwidget.rs) | Ratatui (plus léger) |
| **Sandbox** | macOS + Linux + Windows | Linux + Windows |
| **Modèles Locaux** | Ollama, LMStudio | Non implémenté |
| **Multi-Agent** | Oui (spawn_agent, send_input, wait) | Basique |
| **Network Proxy** | Complet avec politique | Non |
| **Shell Snapshots** | Capture état shell complet | Non |

### 1.2 Structure des Crates Codex

```
codex-rs/
├── core/                    # Logique métier centrale (192KB codex.rs)
│   ├── src/
│   │   ├── thread_manager.rs     # Gestion multi-threads
│   │   ├── seatbelt.rs          # Sandbox macOS  
│   │   ├── shell_snapshot.rs    # Capture état shell
│   │   ├── tools/handlers/collab.rs  # Multi-agent
│   │   └── ...
├── ollama/                  # Client Ollama (16KB)
├── lmstudio/               # Client LMStudio (13KB)
├── network-proxy/          # Proxy réseau avec politiques (130KB+)
├── tui/                    # Interface terminal avancée
└── protocol/               # Types et événements partagés
```

---

## 2. Fonctionnalités Critiques Manquantes

### 2.1 Sandbox macOS Seatbelt ⚠️ CRITIQUE

**Statut dans Cortex-CLI:** Non implémenté  
**Impact:** Les utilisateurs macOS n'ont aucune isolation de sandbox

**Implémentation Codex:**

```rust
// codex-rs/core/src/seatbelt.rs
pub(crate) const MACOS_PATH_TO_SEATBELT_EXECUTABLE: &str = "/usr/bin/sandbox-exec";

pub async fn spawn_command_under_seatbelt(
    command: Vec<String>,
    command_cwd: PathBuf,
    sandbox_policy: &SandboxPolicy,
    sandbox_policy_cwd: &Path,
    stdio_policy: StdioPolicy,
    mut env: HashMap<String, String>,
) -> std::io::Result<Child> {
    let args = create_seatbelt_command_args(command, sandbox_policy, sandbox_policy_cwd);
    env.insert(CODEX_SANDBOX_ENV_VAR.to_string(), "seatbelt".to_string());
    spawn_child_async(
        PathBuf::from(MACOS_PATH_TO_SEATBELT_EXECUTABLE),
        args,
        arg0,
        command_cwd,
        sandbox_policy,
        stdio_policy,
        env,
    ).await
}
```

**Fichiers de politique Seatbelt:**
- `seatbelt_base_policy.sbpl` - Politique de base (3.5KB)
- `seatbelt_network_policy.sbpl` - Politique réseau (1KB)

**Fonctionnalités clés:**
1. Isolation du système de fichiers avec racines inscriptibles
2. Contrôle du réseau (désactivé par défaut)
3. Exclusion de sous-chemins en lecture seule (`.git`, `.codex`)
4. Canonicalisation des chemins pour éviter les contournements

**Recommandation:** Créer `cortex-macos-sandbox` avec:
- Wrapping des commandes via `/usr/bin/sandbox-exec`
- Génération dynamique de politiques SBPL
- Protection des dossiers sensibles (`.git`, `.cortex`)

---

## 3. Système de Collaboration Multi-Agents

**Statut dans Cortex-CLI:** Implémentation basique des sous-agents  
**Localisation Codex:** `core/src/tools/handlers/collab.rs` (42KB)

### 3.1 Outils de Collaboration

```rust
// Handlers disponibles dans Codex
match tool_name.as_str() {
    "spawn_agent" => spawn::handle(session, turn, call_id, arguments).await,
    "send_input" => send_input::handle(session, turn, call_id, arguments).await,
    "wait" => wait::handle(session, turn, call_id, arguments).await,
    "close_agent" => close_agent::handle(session, turn, call_id, arguments).await,
}
```

### 3.2 spawn_agent - Création d'Agents Enfants

```rust
#[derive(Debug, Deserialize)]
struct SpawnAgentArgs {
    message: String,
    agent_type: Option<AgentRole>,  // Default, Researcher, Coder, etc.
}

pub async fn handle(...) -> Result<ToolOutput, FunctionCallError> {
    // Vérification de la profondeur d'imbrication
    let child_depth = next_thread_spawn_depth(&session_source);
    if exceeds_thread_spawn_depth_limit(child_depth) {
        return Err(FunctionCallError::RespondToModel(
            "Agent depth limit reached. Solve the task yourself.".to_string(),
        ));
    }
    
    // Événements de télémétrie
    session.send_event(&turn, CollabAgentSpawnBeginEvent { ... }.into()).await;
    
    // Création du nouvel agent avec configuration héritée
    let config = build_agent_spawn_config(&base_instructions, turn, child_depth)?;
    let new_thread_id = session.services.agent_control
        .spawn_agent(config, prompt, Some(session_source))
        .await?;
    
    session.send_event(&turn, CollabAgentSpawnEndEvent { ... }.into()).await;
    
    Ok(ToolOutput::Function {
        content: serde_json::to_string(&SpawnAgentResult { agent_id: new_thread_id.to_string() })?,
        success: Some(true),
        content_items: None,
    })
}
```

### 3.3 send_input - Communication avec les Agents

```rust
#[derive(Debug, Deserialize)]
struct SendInputArgs {
    id: String,           // ID de l'agent cible
    message: String,      // Message à envoyer
    #[serde(default)]
    interrupt: bool,      // Interrompre l'agent avant d'envoyer
}
```

### 3.4 wait - Attente de Complétion

```rust
#[derive(Debug, Deserialize)]
struct WaitArgs {
    ids: Vec<String>,        // IDs des agents à surveiller
    timeout_ms: Option<i64>, // Timeout (min: 10s, max: 5min, défaut: 30s)
}

// Constantes de timeout
pub(crate) const MIN_WAIT_TIMEOUT_MS: i64 = 10_000;
pub(crate) const DEFAULT_WAIT_TIMEOUT_MS: i64 = 30_000;
pub(crate) const MAX_WAIT_TIMEOUT_MS: i64 = 300_000;
```

### 3.5 Événements de Collaboration

```rust
// Événements émis pendant la collaboration
CollabAgentSpawnBeginEvent { call_id, sender_thread_id, prompt }
CollabAgentSpawnEndEvent { call_id, sender_thread_id, new_thread_id, prompt, status }
CollabAgentInteractionBeginEvent { call_id, sender_thread_id, receiver_thread_id, prompt }
CollabAgentInteractionEndEvent { ... }
CollabWaitingBeginEvent { sender_thread_id, receiver_thread_ids, call_id }
CollabWaitingEndEvent { sender_thread_id, call_id, statuses }
CollabCloseBeginEvent { call_id, sender_thread_id, receiver_thread_id }
CollabCloseEndEvent { ... }
```

**Recommandation pour Cortex-CLI:**
1. Implémenter `AgentControl` avec gestion d'état (`AgentStatus`)
2. Ajouter les 4 handlers de collaboration
3. Gérer la profondeur d'imbrication (limite de ~5 niveaux)
4. Émettre des événements pour le monitoring/debugging

---

## 4. Intégrations Modèles Locaux (OSS)

### 4.1 Client Ollama

**Localisation:** `codex-rs/ollama/src/client.rs` (16KB)

```rust
pub struct OllamaClient {
    client: reqwest::Client,
    host_root: String,
    uses_openai_compat: bool,
}

impl OllamaClient {
    /// Vérifie qu'un serveur Ollama est accessible
    pub async fn try_from_oss_provider(config: &Config) -> io::Result<Self> {
        let provider = config.model_providers.get(OLLAMA_OSS_PROVIDER_ID)?;
        Self::try_from_provider(provider).await
    }
    
    /// Liste des modèles disponibles
    pub async fn fetch_models(&self) -> io::Result<Vec<String>> {
        let tags_url = format!("{}/api/tags", self.host_root);
        let resp = self.client.get(tags_url).send().await?;
        // Parse JSON response...
    }
    
    /// Télécharge un modèle avec reporting de progression
    pub async fn pull_model_stream(&self, model: &str) 
        -> io::Result<BoxStream<'static, PullEvent>> 
    {
        let url = format!("{}/api/pull", self.host_root);
        let resp = self.client
            .post(url)
            .json(&serde_json::json!({"model": model, "stream": true}))
            .send().await?;
        // Stream parsing...
    }
    
    /// Version du serveur
    pub async fn fetch_version(&self) -> io::Result<Option<Version>> {
        let version_url = format!("{}/api/version", self.host_root);
        // ...
    }
}
```

**Events de téléchargement:**
```rust
pub enum PullEvent {
    Status(String),
    ChunkProgress { completed: u64, total: u64, digest: String },
    Success,
    Error(String),
}
```

### 4.2 Client LMStudio

**Localisation:** `codex-rs/lmstudio/src/client.rs` (13KB)

```rust
pub struct LmStudioClient {
    client: reqwest::Client,
    host_root: String,
}

impl LmStudioClient {
    /// Liste des modèles LMStudio
    pub async fn list_models(&self) -> io::Result<Vec<LmStudioModel>> {
        let url = format!("{}/v1/models", self.host_root);
        // ...
    }
    
    /// Charge un modèle en arrière-plan
    pub async fn load_model(&self, model: &str) -> io::Result<()> {
        let url = format!("{}/v1/models/load", self.host_root);
        // ...
    }
}
```

**Recommandation pour Cortex-CLI:**
1. Créer `cortex-ollama/` avec:
   - Détection automatique du serveur
   - Listing des modèles
   - Auto-pull avec progression
   - Support OpenAI-compatible endpoint
2. Créer `cortex-lmstudio/` pour l'intégration LMStudio
3. Ajouter flag `--oss` au CLI pour basculer facilement

---

## 5. Sandbox macOS (Seatbelt)

### 5.1 Architecture

```
┌─────────────────────────────────────────┐
│           Processus Parent              │
│  ┌───────────────────────────────────┐  │
│  │     create_seatbelt_command_args  │  │
│  │  - Génère politique SBPL          │  │
│  │  - Configure racines inscriptibles│  │
│  │  - Définit exclusions lecture     │  │
│  └───────────────────────────────────┘  │
│                    │                    │
│                    ▼                    │
│  ┌───────────────────────────────────┐  │
│  │     /usr/bin/sandbox-exec         │  │
│  │  -p POLITIQUE -DVAR=VAL -- CMD    │  │
│  └───────────────────────────────────┘  │
└─────────────────────────────────────────┘
                    │
                    ▼
┌─────────────────────────────────────────┐
│       Processus Enfant (Sandboxé)       │
│  - Lecture fichiers: autorisée          │
│  - Écriture: uniquement racines config  │
│  - Réseau: désactivé par défaut         │
│  - .git, .codex: protégés               │
└─────────────────────────────────────────┘
```

### 5.2 Politique de Base (seatbelt_base_policy.sbpl)

```scheme
(version 1)
(deny default)

; Permettre l'exécution de processus
(allow process-exec*)
(allow process-fork)

; Permettre les opérations système de base
(allow sysctl-read)
(allow system-socket)

; Permettre la lecture des fichiers système
(allow file-read*
    (literal "/")
    (subpath "/usr")
    (subpath "/System")
    (subpath "/Library")
    (subpath "/private/var/db")
)

; Permettre les opérations mach et IPC
(allow mach-lookup)
(allow ipc-posix-shm-read*)

; Variables d'environnement pour le cache Darwin
(allow file-read* file-write*
    (subpath (param "DARWIN_USER_CACHE_DIR"))
)
```

### 5.3 Génération Dynamique de Politique

```rust
fn create_seatbelt_command_args(
    command: Vec<String>,
    sandbox_policy: &SandboxPolicy,
    sandbox_policy_cwd: &Path,
) -> Vec<String> {
    let (file_write_policy, file_write_dir_params) = {
        if sandbox_policy.has_full_disk_write_access() {
            (r#"(allow file-write* (regex #"^/"))"#.to_string(), Vec::new())
        } else {
            let writable_roots = sandbox_policy.get_writable_roots_with_cwd(sandbox_policy_cwd);
            
            let mut writable_folder_policies: Vec<String> = Vec::new();
            let mut file_write_params = Vec::new();
            
            for (index, wr) in writable_roots.iter().enumerate() {
                let canonical_root = wr.root.canonicalize().unwrap_or(wr.root.clone());
                let root_param = format!("WRITABLE_ROOT_{index}");
                
                if wr.read_only_subpaths.is_empty() {
                    writable_folder_policies.push(
                        format!("(subpath (param \"{root_param}\"))")
                    );
                } else {
                    // Exclure .git et .codex avec require-not
                    let mut require_parts = vec![
                        format!("(subpath (param \"{root_param}\"))")
                    ];
                    for (subpath_index, ro) in wr.read_only_subpaths.iter().enumerate() {
                        let ro_param = format!("WRITABLE_ROOT_{index}_RO_{subpath_index}");
                        require_parts.push(
                            format!("(require-not (subpath (param \"{ro_param}\")))")
                        );
                    }
                    writable_folder_policies.push(
                        format!("(require-all {} )", require_parts.join(" "))
                    );
                }
            }
            
            (format!("(allow file-write*\n{}\n)", 
                writable_folder_policies.join(" ")), file_write_params)
        }
    };
    
    // Construire les arguments sandbox-exec
    let mut seatbelt_args = vec!["-p".to_string(), full_policy];
    for (key, value) in dir_params {
        seatbelt_args.push(format!("-D{key}={}", value.to_string_lossy()));
    }
    seatbelt_args.push("--".to_string());
    seatbelt_args.extend(command);
    seatbelt_args
}
```

---

## 6. Network Proxy

**Localisation:** `codex-rs/network-proxy/src/` (130KB+ total)

### 6.1 Architecture

```
┌──────────────────────────────────────────────────────────┐
│                    Network Proxy                          │
│  ┌────────────────┐  ┌─────────────┐  ┌───────────────┐  │
│  │  http_proxy.rs │  │  policy.rs  │  │  runtime.rs   │  │
│  │    (22KB)      │  │   (15KB)    │  │    (34KB)     │  │
│  └────────────────┘  └─────────────┘  └───────────────┘  │
│         │                   │                 │          │
│         ▼                   ▼                 ▼          │
│  ┌────────────────────────────────────────────────────┐  │
│  │                    state.rs (15KB)                 │  │
│  │  - Gestion des connexions                          │  │
│  │  - Cache des politiques                            │  │
│  │  - Métriques                                       │  │
│  └────────────────────────────────────────────────────┘  │
└──────────────────────────────────────────────────────────┘
```

### 6.2 Système de Politique

```rust
// codex-rs/network-proxy/src/policy.rs

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Host(String);

impl Host {
    pub fn parse(input: &str) -> Result<Self> {
        let normalized = normalize_host(input);
        ensure!(!normalized.is_empty(), "host is empty");
        Ok(Self(normalized))
    }
}

/// Vérifie si l'hôte est une adresse de loopback
pub fn is_loopback_host(host: &Host) -> bool {
    let host = host.as_str();
    if host == "localhost" { return true; }
    if let Ok(ip) = host.parse::<IpAddr>() {
        return ip.is_loopback();
    }
    false
}

/// Vérifie si une IP est non-publique (protection SSRF)
pub fn is_non_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => is_non_public_ipv4(ip),
        IpAddr::V6(ip) => is_non_public_ipv6(ip),
    }
}

fn is_non_public_ipv4(ip: Ipv4Addr) -> bool {
    ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_multicast()
        || ip.is_broadcast()
        || ipv4_in_cidr(ip, [100, 64, 0, 0], 10)   // CGNAT
        || ipv4_in_cidr(ip, [192, 0, 0, 0], 24)    // IETF Protocol
        || ipv4_in_cidr(ip, [192, 0, 2, 0], 24)    // TEST-NET-1
        // ... autres plages réservées
}
```

### 6.3 Patterns de Domaine

```rust
pub(crate) enum DomainPattern {
    Any,                        // "*" - tout autoriser
    ApexAndSubdomains(String),  // "**.example.com" - apex + sous-domaines
    SubdomainsOnly(String),     // "*.example.com" - sous-domaines uniquement
    Exact(String),              // "example.com" - exact match
}

impl DomainPattern {
    pub(crate) fn allows(&self, candidate: &DomainPattern) -> bool {
        match self {
            DomainPattern::Any => true,
            DomainPattern::Exact(domain) => match candidate {
                DomainPattern::Exact(candidate) => domain_eq(candidate, domain),
                _ => false,
            },
            DomainPattern::SubdomainsOnly(domain) => match candidate {
                DomainPattern::Any => false,
                DomainPattern::Exact(candidate) => is_strict_subdomain(candidate, domain),
                DomainPattern::SubdomainsOnly(candidate) => is_subdomain_or_equal(candidate, domain),
                DomainPattern::ApexAndSubdomains(candidate) => is_strict_subdomain(candidate, domain),
            },
            // ...
        }
    }
}
```

### 6.4 Configuration Réseau

```rust
// Modes de réseau
pub enum NetworkMode {
    Full,      // Tout autorisé
    Limited,   // Méthodes sûres uniquement (GET, HEAD, OPTIONS)
    Disabled,  // Aucun réseau
}

impl NetworkMode {
    pub fn allows_method(&self, method: &str) -> bool {
        match self {
            NetworkMode::Full => true,
            NetworkMode::Limited => matches!(method.to_uppercase().as_str(), 
                "GET" | "HEAD" | "OPTIONS"),
            NetworkMode::Disabled => false,
        }
    }
}
```

**Recommandation pour Cortex-CLI:**
1. Créer `cortex-network-proxy/` avec:
   - Proxy HTTP/HTTPS avec filtrage
   - Politique de domaines avec globs
   - Protection SSRF (validation IP non-publiques)
   - Interface d'administration
2. Intégrer avec le système de sandbox

---

## 7. Shell Snapshot System

**Localisation:** `codex-rs/core/src/shell_snapshot.rs` (24KB)

### 7.1 Concept

Capture l'état complet du shell (variables d'environnement, fonctions, aliases, options) pour permettre:
- Restauration d'environnement entre sessions
- Débogage de problèmes d'environnement
- Continuité de travail

### 7.2 Implémentation

```rust
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShellSnapshot {
    pub path: PathBuf,  // Chemin vers le fichier de snapshot
}

const SNAPSHOT_TIMEOUT: Duration = Duration::from_secs(10);
const SNAPSHOT_RETENTION: Duration = Duration::from_secs(60 * 60 * 24 * 7); // 7 jours
const SNAPSHOT_DIR: &str = "shell_snapshots";
const EXCLUDED_EXPORT_VARS: &[&str] = &["PWD", "OLDPWD"];  // Variables exclues

impl ShellSnapshot {
    pub fn start_snapshotting(
        codex_home: PathBuf,
        session_id: ThreadId,
        shell: &mut Shell,
        otel_manager: OtelManager,
    ) {
        let (shell_snapshot_tx, shell_snapshot_rx) = watch::channel(None);
        shell.shell_snapshot = shell_snapshot_rx;
        
        tokio::spawn(async move {
            let snapshot = ShellSnapshot::try_new(&codex_home, session_id, &shell).await;
            let _ = shell_snapshot_tx.send(snapshot.map(Arc::new));
        });
    }
}
```

### 7.3 Scripts de Capture par Shell

**Zsh:**
```bash
if [[ -n "$ZDOTDIR" ]]; then
  rc="$ZDOTDIR/.zshrc"
else
  rc="$HOME/.zshrc"
fi
[[ -r "$rc" ]] && . "$rc"
print '# Snapshot file'
print '# Unset all aliases to avoid conflicts with functions'
print 'unalias -a 2>/dev/null || true'
print '# Functions'
functions
print ''
setopt_count=$(setopt | wc -l | tr -d ' ')
print "# setopts $setopt_count"
setopt | sed 's/^/setopt /'
print ''
alias_count=$(alias -L | wc -l | tr -d ' ')
print "# aliases $alias_count"
alias -L
print ''
# Exports filtrés...
```

**Bash:**
```bash
if [ -z "$BASH_ENV" ] && [ -r "$HOME/.bashrc" ]; then
  . "$HOME/.bashrc"
fi
echo '# Snapshot file'
echo '# Functions'
declare -f
echo ''
bash_opts=$(set -o | awk '$2=="on"{print $1}')
echo "# setopts $bash_opt_count"
printf 'set -o %s\n' $bash_opts
echo ''
echo "# aliases $alias_count"
alias -p
echo ''
# Exports...
```

### 7.4 Nettoyage Automatique

```rust
pub async fn cleanup_stale_snapshots(
    codex_home: &Path, 
    active_session_id: ThreadId
) -> Result<()> {
    let snapshot_dir = codex_home.join(SNAPSHOT_DIR);
    let mut entries = fs::read_dir(&snapshot_dir).await?;
    let now = SystemTime::now();
    
    while let Some(entry) = entries.next_entry().await? {
        let (session_id, _) = file_name.rsplit_once('.')?;
        
        // Ne pas supprimer la session active
        if session_id == active_session_id.to_string() { continue; }
        
        // Supprimer si orphelin ou trop vieux
        let rollout_path = find_thread_path_by_id_str(codex_home, session_id).await?;
        if rollout_path.is_none() {
            remove_snapshot_file(&path).await;
            continue;
        }
        
        let modified = fs::metadata(&rollout_path).await?.modified()?;
        if now.duration_since(modified).ok()
            .is_some_and(|age| age >= SNAPSHOT_RETENTION) 
        {
            remove_snapshot_file(&path).await;
        }
    }
    Ok(())
}
```

---

## 8. ThreadManager et Gestion des Sessions

**Localisation:** `codex-rs/core/src/thread_manager.rs` (19KB)

### 8.1 Architecture

```rust
pub struct ThreadManager {
    state: Arc<ThreadManagerState>,
}

struct ThreadManagerState {
    threads: Arc<RwLock<HashMap<ThreadId, Arc<CodexThread>>>>,
    thread_created_tx: broadcast::Sender<ThreadId>,
    auth_manager: Arc<AuthManager>,
    models_manager: Arc<ModelsManager>,
    skills_manager: Arc<SkillsManager>,
    session_source: SessionSource,
}
```

### 8.2 Opérations Principales

```rust
impl ThreadManager {
    /// Créer un nouveau thread
    pub async fn start_thread(&self, config: Config) -> CodexResult<NewThread>;
    
    /// Reprendre depuis un fichier rollout
    pub async fn resume_thread_from_rollout(
        &self,
        config: Config,
        rollout_path: PathBuf,
        auth_manager: Arc<AuthManager>,
    ) -> CodexResult<NewThread>;
    
    /// Fork d'un thread existant à une position donnée
    pub async fn fork_thread(
        &self,
        nth_user_message: usize,  // Position de coupure
        config: Config,
        path: PathBuf,
    ) -> CodexResult<NewThread>;
    
    /// Supprimer et fermer tous les threads
    pub async fn remove_and_close_all_threads(&self) -> CodexResult<()>;
    
    /// S'abonner aux créations de threads
    pub fn subscribe_thread_created(&self) -> broadcast::Receiver<ThreadId>;
}
```

### 8.3 Troncature pour Fork

```rust
/// Tronque l'historique avant le n-ième message utilisateur
fn truncate_before_nth_user_message(
    history: InitialHistory, 
    n: usize
) -> InitialHistory {
    let items = history.get_rollout_items();
    let rolled = truncation::truncate_rollout_before_nth_user_message_from_start(&items, n);
    
    if rolled.is_empty() {
        InitialHistory::New
    } else {
        InitialHistory::Forked(rolled)
    }
}
```

---

## 9. Ghost Snapshot (Undo)

### 9.1 Concept

Système de commits git "fantômes" qui permettent l'annulation des modifications sans polluer l'historique git principal.

### 9.2 Configuration

```toml
[ghost_snapshot]
ignore_large_untracked_files = 1048576  # 1MB
ignore_large_untracked_dirs = 100       # fichiers
disable_warnings = false
```

### 9.3 Feature Flag

```rust
enum Feature {
    GhostCommit,     // Activer le système d'undo
    // ...
}
```

**Recommandation:** Implémenter un système similaire dans cortex-cli pour permettre:
- Undo des modifications de fichiers
- Restauration d'état après erreur de l'agent
- Travail en toute sécurité

---

## 10. Fonctionnalités TUI Avancées

### 10.1 Backtracking (app_backtrack.rs - 27KB)

Permet de naviguer dans l'historique de la conversation et de revenir à un état précédent.

```rust
// Fonctionnalités de backtracking
- Navigation dans l'historique des messages
- Sélection d'un point de restauration
- Fork à partir d'un message passé
- Visualisation de l'état à chaque point
```

### 10.2 Pager Overlay (pager_overlay.rs - 47KB)

Affichage plein écran pour le contenu long avec scroll.

### 10.3 Resume Picker (resume_picker.rs - 57KB)

Interface pour sélectionner une session à reprendre parmi les sessions passées.

### 10.4 Model Migration (model_migration.rs - 19KB)

Interface pour migrer entre versions de modèles avec prompts appropriés.

### 10.5 Chat Widget Avancé (chatwidget.rs - 216KB)

Fonctionnalités:
- Markdown streaming avec syntax highlighting
- Rendu de diff côte à côte
- Wrapping de texte en direct
- Intégration éditeur externe
- Détection de paste burst (pour terminaux sans bracketed paste)

---

## 11. Priorités d'Implémentation

### 🔴 Priorité 1 - Critique

| Fonctionnalité | Effort | Impact | Justification |
|---------------|--------|--------|---------------|
| macOS Seatbelt Sandbox | Moyen | Élevé | Utilisateurs macOS sans protection |
| Network Proxy | Élevé | Élevé | Isolation réseau essentielle |

### 🟠 Priorité 2 - Important

| Fonctionnalité | Effort | Impact | Justification |
|---------------|--------|--------|---------------|
| Ollama/LMStudio | Bas-Moyen | Élevé | Demande forte pour modèles locaux |
| Multi-Agent Complet | Moyen-Élevé | Élevé | Workflows complexes |
| ThreadManager | Élevé | Moyen | Gestion sessions améliorée |

### 🟡 Priorité 3 - Améliorations

| Fonctionnalité | Effort | Impact | Justification |
|---------------|--------|--------|---------------|
| Shell Snapshots | Moyen | Moyen | UX améliorée |
| Ghost Snapshots | Moyen | Moyen | Sécurité des modifications |
| TUI Backtracking | Moyen | Moyen | Navigation conversations |

---

## 12. Architecture Technique Détaillée

### 12.1 Schéma d'Intégration Proposé

```
┌──────────────────────────────────────────────────────────────────┐
│                          cortex-cli                               │
│  ┌────────────────────────────────────────────────────────────┐  │
│  │                     cortex-engine                           │  │
│  │  ┌─────────────┐  ┌─────────────┐  ┌──────────────────┐   │  │
│  │  │ ThreadMgr   │  │ AgentControl│  │ CollabHandler    │   │  │
│  │  │ (nouveau)   │  │ (nouveau)   │  │ (nouveau)        │   │  │
│  │  └─────────────┘  └─────────────┘  └──────────────────┘   │  │
│  └────────────────────────────────────────────────────────────┘  │
│                              │                                    │
│                              ▼                                    │
│  ┌────────────────────────────────────────────────────────────┐  │
│  │                   Nouveaux Crates                           │  │
│  │  ┌───────────┐  ┌────────────┐  ┌─────────────────────┐   │  │
│  │  │cortex-    │  │cortex-     │  │cortex-macos-sandbox │   │  │
│  │  │ollama     │  │lmstudio    │  │(seatbelt)           │   │  │
│  │  └───────────┘  └────────────┘  └─────────────────────┘   │  │
│  │                                                             │  │
│  │  ┌───────────────────────┐  ┌────────────────────────┐    │  │
│  │  │cortex-network-proxy   │  │cortex-shell-snapshot   │    │  │
│  │  └───────────────────────┘  └────────────────────────┘    │  │
│  └────────────────────────────────────────────────────────────┘  │
└──────────────────────────────────────────────────────────────────┘
```

### 12.2 Dépendances Suggérées

```toml
# Cargo.toml additions

[workspace.dependencies]
# Pour Ollama/LMStudio
reqwest = { version = "0.12", features = ["json", "stream"] }
semver = "1.0"
async-stream = "0.3"

# Pour Network Proxy
globset = "0.4"
hyper = { version = "1.0", features = ["server", "http1"] }
hyper-util = "0.1"

# Pour Seatbelt (macOS)
libc = "0.2"
```

### 12.3 Tests Recommandés

1. **Sandbox macOS:**
   - Test d'isolation fichiers
   - Test de blocage réseau
   - Test de protection .git/.cortex

2. **Multi-Agent:**
   - Test de profondeur d'imbrication
   - Test de timeout wait
   - Test de communication inter-agents

3. **Ollama:**
   - Test de détection serveur
   - Test de listing modèles
   - Test de pull avec progression

---

## Conclusion

L'intégration de ces fonctionnalités de Codex dans cortex-cli permettrait:

1. **Sécurité renforcée** avec le sandbox macOS et le network proxy
2. **Flexibilité accrue** avec les modèles locaux (Ollama, LMStudio)
3. **Workflows avancés** avec le système multi-agents
4. **Meilleure UX** avec shell snapshots et ghost commits
5. **Gestion sessions améliorée** avec ThreadManager

La priorité devrait être donnée au sandbox macOS (impact sécurité immédiat) et à l'intégration Ollama (demande forte de la communauté).

---

*Document généré à partir de l'analyse du code source OpenAI Codex (https://github.com/openai/codex)*  
*Date: 2026-01-27*
