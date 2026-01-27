# RECOMMANDATIONS - Fonctionnalités Codex à Intégrer dans Cortex-CLI

Ce document analyse en détail les fonctionnalités d'OpenAI Codex qui pourraient enrichir cortex-cli. Il fournit une documentation technique complète des implémentations existantes de Codex et des recommandations de portage.

**Dernière mise à jour:** 2026-01-27  
**Source:** Analyse du dépôt officiel OpenAI Codex (https://github.com/openai/codex)  
**Version Codex analysée:** 0.90.0-alpha

---

## Table des Matières

1. [Vue d'Ensemble](#1-vue-densemble)
2. [Comparaison Détaillée Codex vs Cortex-CLI](#2-comparaison-détaillée-codex-vs-cortex-cli)
3. [Fonctionnalités Critiques Manquantes](#3-fonctionnalités-critiques-manquantes)
4. [Système de Collaboration Multi-Agents](#4-système-de-collaboration-multi-agents)
5. [Intégrations Modèles Locaux (OSS)](#5-intégrations-modèles-locaux-oss)
6. [Sandbox macOS (Seatbelt)](#6-sandbox-macos-seatbelt)
7. [Network Proxy Avancé](#7-network-proxy-avancé)
8. [Shell Snapshot System](#8-shell-snapshot-system)
9. [ThreadManager et Gestion des Sessions](#9-threadmanager-et-gestion-des-sessions)
10. [Ghost Snapshot (Undo)](#10-ghost-snapshot-undo)
11. [Fonctionnalités TUI Avancées](#11-fonctionnalités-tui-avancées)
12. [Système de Feature Flags](#12-système-de-feature-flags)
13. [Modes de Collaboration](#13-modes-de-collaboration)
14. [Starlark Execution Policy](#14-starlark-execution-policy)
15. [Priorités d'Implémentation](#15-priorités-dimplémentation)
16. [Architecture Technique Détaillée](#16-architecture-technique-détaillée)

---

## 1. Vue d'Ensemble

### 1.1 Philosophie des Projets

| Aspect | OpenAI Codex | Cortex-CLI |
|--------|--------------|------------|
| **Focus** | Agent de coding intégré ChatGPT | Agent CLI modulaire |
| **Architecture** | Monorepo avec crates spécialisés | Monorepo avec crates spécialisés |
| **Langage** | Rust (Edition 2024) | Rust |
| **TUI** | Ratatui (chatwidget 215KB+) | Ratatui + OpenTUI |
| **Sandbox** | macOS + Linux + Windows | macOS + Linux + Windows |
| **Modèles Locaux** | Ollama, LMStudio | Ollama, LMStudio |

### 1.2 Structure des Crates Codex (2026)

```
codex-rs/
├── core/                    # Logique métier centrale (188KB codex.rs)
│   ├── src/
│   │   ├── thread_manager.rs     # Gestion multi-threads (19KB)
│   │   ├── seatbelt.rs          # Sandbox macOS (24KB)
│   │   ├── shell_snapshot.rs    # Capture état shell (24KB)
│   │   ├── tools/handlers/collab.rs  # Multi-agent (43KB)
│   │   ├── features.rs          # Feature flags (14KB)
│   │   └── ...
├── ollama/                  # Client Ollama complet
├── lmstudio/               # Client LMStudio
├── network-proxy/          # Proxy réseau avec politiques (130KB+)
│   ├── policy.rs           # Gestion des domaines (15KB)
│   ├── http_proxy.rs       # Proxy HTTP (22KB)
│   ├── runtime.rs          # Runtime du proxy (34KB)
│   └── state.rs            # État et métriques (15KB)
├── tui/                    # Interface terminal avancée (1MB+)
│   ├── app.rs              # Application principale (120KB)
│   ├── chatwidget.rs       # Widget chat (216KB)
│   ├── app_backtrack.rs    # Historique navigation (27KB)
│   ├── pager_overlay.rs    # Overlay scrollable (46KB)
│   └── resume_picker.rs    # Sélection sessions (57KB)
├── execpolicy/             # Politiques Starlark
├── protocol/               # Types et événements partagés
├── app-server/             # Serveur JSON-RPC pour IDE
├── app-server-protocol/    # Protocole app-server
└── mcp-server/             # Mode serveur MCP
```

---

## 2. Comparaison Détaillée Codex vs Cortex-CLI

### 2.1 Fonctionnalités Implémentées

| Fonctionnalité | Codex | Cortex-CLI | Notes |
|----------------|:-----:|:----------:|-------|
| **Sandbox Linux (Landlock)** | ✅ | ✅ | Équivalent |
| **Sandbox macOS (Seatbelt)** | ✅ | ✅ | Cortex a une implémentation complète |
| **Sandbox Windows** | ✅ | ✅ | Restricted token |
| **Client Ollama** | ✅ | ✅ | Équivalent |
| **Client LMStudio** | ✅ | ✅ | Équivalent |
| **TUI Ratatui** | ✅ | ✅ | Codex plus avancé |
| **MCP Server** | ✅ | ✅ | Équivalent |
| **MCP Client** | ✅ | ✅ | Équivalent |
| **Session Resume** | ✅ | ✅ | Via cortex-resume |
| **Code Review** | ✅ | ✅ | Via cortex-review |
| **Apply Patch** | ✅ | ✅ | Via cortex-apply-patch |
| **Ghost/Undo** | ✅ | ✅ | Via cortex-ghost |
| **Rate Limiting** | ❌ | ✅ | Cortex uniquement |
| **GUI Desktop** | ❌ | ✅ | Cortex a Tauri GUI |

### 2.2 Fonctionnalités Manquantes dans Cortex-CLI

| Fonctionnalité | Codex | Cortex-CLI | Priorité |
|----------------|:-----:|:----------:|:--------:|
| **Network Proxy Avancé** | ✅ | ❌ | 🔴 Critique |
| **Multi-Agent Collaboration** | ✅ | ❌ | 🔴 Critique |
| **Shell Snapshot** | ✅ | ❌ | 🟠 Important |
| **ThreadManager Complet** | ✅ | ❌ | 🟠 Important |
| **TUI Backtracking** | ✅ | ❌ | 🟡 Utile |
| **Feature Flags Avancés** | ✅ | ⚠️ | 🟡 Utile |
| **Starlark Exec Policy** | ✅ | ❌ | 🟡 Utile |
| **Collaboration Modes** | ✅ | ❌ | 🟡 Utile |
| **Responses WebSocket** | ✅ | ❌ | 🟢 Optionnel |
| **ChatGPT Connectors** | ✅ | ❌ | 🟢 Optionnel |
| **Remote Compaction** | ✅ | ❌ | 🟢 Optionnel |

---

## 3. Fonctionnalités Critiques Manquantes

### 3.1 Network Proxy Avancé ⚠️ CRITIQUE

**Statut dans Cortex-CLI:** Non implémenté  
**Impact:** Pas de contrôle fin du trafic réseau des agents

#### Architecture Codex Network Proxy

```
codex-rs/network-proxy/
├── admin.rs          # Interface d'administration (5.5KB)
├── config.rs         # Configuration proxy (13KB)
├── http_proxy.rs     # Proxy HTTP/HTTPS (22KB)
├── lib.rs            # Point d'entrée
├── main.rs           # Binaire standalone
├── network_policy.rs # Politique réseau (7KB)
├── policy.rs         # Gestion domaines (15KB)
├── proxy.rs          # Logique proxy (5KB)
├── reasons.rs        # Messages d'erreur
├── responses.rs      # Types de réponses
├── runtime.rs        # Runtime async (34KB)
├── state.rs          # État et métriques (15KB)
└── upstream.rs       # Connexions upstream (5.5KB)
```

#### Implémentation Détaillée - policy.rs

```rust
// codex-rs/network-proxy/src/policy.rs

/// A normalized host string for policy evaluation.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Host(String);

impl Host {
    pub fn parse(input: &str) -> Result<Self> {
        let normalized = normalize_host(input);
        ensure!(!normalized.is_empty(), "host is empty");
        Ok(Self(normalized))
    }
}

/// Returns true if the host is a loopback hostname or IP literal.
pub fn is_loopback_host(host: &Host) -> bool {
    let host = host.as_str();
    let host = host.split_once('%').map(|(ip, _)| ip).unwrap_or(host);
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
        || ipv4_in_cidr(ip, [100, 64, 0, 0], 10)   // CGNAT (RFC 6598)
        || ipv4_in_cidr(ip, [192, 0, 0, 0], 24)    // IETF Protocol
        || ipv4_in_cidr(ip, [192, 0, 2, 0], 24)    // TEST-NET-1
        || ipv4_in_cidr(ip, [198, 18, 0, 0], 15)   // Benchmarking
        || ipv4_in_cidr(ip, [198, 51, 100, 0], 24) // TEST-NET-2
        || ipv4_in_cidr(ip, [203, 0, 113, 0], 24)  // TEST-NET-3
        || ipv4_in_cidr(ip, [240, 0, 0, 0], 4)     // Reserved
}

/// Domain patterns for access control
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
                DomainPattern::SubdomainsOnly(candidate) => 
                    is_subdomain_or_equal(candidate, domain),
                DomainPattern::ApexAndSubdomains(candidate) => 
                    is_strict_subdomain(candidate, domain),
            },
            DomainPattern::ApexAndSubdomains(domain) => match candidate {
                DomainPattern::Any => false,
                DomainPattern::Exact(candidate) => is_subdomain_or_equal(candidate, domain),
                DomainPattern::SubdomainsOnly(candidate) => 
                    is_subdomain_or_equal(candidate, domain),
                DomainPattern::ApexAndSubdomains(candidate) => 
                    is_subdomain_or_equal(candidate, domain),
            },
        }
    }
}
```

#### Configuration Réseau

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

**Recommandation:** Créer `cortex-network-proxy/` avec:
- Proxy HTTP/HTTPS transparent avec filtrage
- Système de politiques de domaines avec wildcards
- Protection SSRF complète (validation IP non-publiques)
- Support des métriques et logging
- Interface d'administration

---

## 4. Système de Collaboration Multi-Agents

**Statut dans Cortex-CLI:** Non implémenté  
**Localisation Codex:** `core/src/tools/handlers/collab.rs` (43KB)

### 4.1 Outils de Collaboration Disponibles

```rust
// Handlers disponibles dans Codex
match tool_name.as_str() {
    "spawn_agent" => spawn::handle(session, turn, call_id, arguments).await,
    "send_input" => send_input::handle(session, turn, call_id, arguments).await,
    "wait" => wait::handle(session, turn, call_id, arguments).await,
    "close_agent" => close_agent::handle(session, turn, call_id, arguments).await,
}
```

### 4.2 spawn_agent - Création d'Agents Enfants

```rust
#[derive(Debug, Deserialize)]
struct SpawnAgentArgs {
    message: String,
    agent_type: Option<AgentRole>,  // Default, Researcher, Coder, etc.
}

pub async fn handle(...) -> Result<ToolOutput, FunctionCallError> {
    let args: SpawnAgentArgs = parse_arguments(&arguments)?;
    let agent_role = args.agent_type.unwrap_or(AgentRole::Default);
    let prompt = args.message;
    
    // Vérification de la profondeur d'imbrication
    let session_source = turn.client.get_session_source();
    let child_depth = next_thread_spawn_depth(&session_source);
    if exceeds_thread_spawn_depth_limit(child_depth) {
        return Err(FunctionCallError::RespondToModel(
            "Agent depth limit reached. Solve the task yourself.".to_string(),
        ));
    }
    
    // Événements de télémétrie
    session.send_event(&turn, CollabAgentSpawnBeginEvent { 
        call_id: call_id.clone(),
        sender_thread_id: session.conversation_id,
        prompt: prompt.clone(),
    }.into()).await;
    
    // Création de la configuration pour le nouvel agent
    let mut config = build_agent_spawn_config(
        &session.get_base_instructions().await, 
        turn.as_ref(), 
        child_depth
    )?;
    agent_role.apply_to_config(&mut config)
        .map_err(FunctionCallError::RespondToModel)?;
    
    // Spawn du nouvel agent
    let result = session.services.agent_control
        .spawn_agent(
            config, 
            prompt.clone(), 
            Some(SessionSource::SubAgent(SubAgentSource::ThreadSpawn {
                parent_thread_id: session.conversation_id,
                depth: child_depth,
            }))
        ).await;
    
    let (new_thread_id, status) = match &result {
        Ok(thread_id) => (
            Some(*thread_id),
            session.services.agent_control.get_status(*thread_id).await
        ),
        Err(_) => (None, AgentStatus::NotFound),
    };
    
    session.send_event(&turn, CollabAgentSpawnEndEvent { 
        call_id, sender_thread_id: session.conversation_id,
        new_thread_id, prompt, status
    }.into()).await;
    
    let new_thread_id = result?;
    
    Ok(ToolOutput::Function {
        content: serde_json::to_string(&SpawnAgentResult { 
            agent_id: new_thread_id.to_string() 
        })?,
        success: Some(true),
        content_items: None,
    })
}
```

### 4.3 send_input - Communication Inter-Agents

```rust
#[derive(Debug, Deserialize)]
struct SendInputArgs {
    id: String,           // ID de l'agent cible
    message: String,      // Message à envoyer
    #[serde(default)]
    interrupt: bool,      // Interrompre l'agent avant d'envoyer
}

pub async fn handle(...) -> Result<ToolOutput, FunctionCallError> {
    let args: SendInputArgs = parse_arguments(&arguments)?;
    let receiver_thread_id = agent_id(&args.id)?;
    let prompt = args.message;
    
    if prompt.trim().is_empty() {
        return Err(FunctionCallError::RespondToModel(
            "Empty message can't be sent to an agent".to_string(),
        ));
    }
    
    // Option d'interruption avant envoi
    if args.interrupt {
        session.services.agent_control
            .interrupt_agent(receiver_thread_id)
            .await
            .map_err(|err| collab_agent_error(receiver_thread_id, err))?;
    }
    
    // Envoi du prompt
    let submission_id = session.services.agent_control
        .send_prompt(receiver_thread_id, prompt.clone())
        .await?;
    
    Ok(ToolOutput::Function {
        content: serde_json::to_string(&SendInputResult { submission_id })?,
        success: Some(true),
        content_items: None,
    })
}
```

### 4.4 wait - Attente de Complétion

```rust
#[derive(Debug, Deserialize)]
struct WaitArgs {
    ids: Vec<String>,        // IDs des agents à surveiller
    timeout_ms: Option<i64>, // Timeout (min: 10s, max: 5min, défaut: 30s)
}

// Constantes de timeout
pub(crate) const MIN_WAIT_TIMEOUT_MS: i64 = 10_000;    // 10 secondes
pub(crate) const DEFAULT_WAIT_TIMEOUT_MS: i64 = 30_000; // 30 secondes
pub(crate) const MAX_WAIT_TIMEOUT_MS: i64 = 300_000;   // 5 minutes

#[derive(Debug, Serialize)]
struct WaitResult {
    status: HashMap<ThreadId, AgentStatus>,
    timed_out: bool,
}

pub async fn handle(...) -> Result<ToolOutput, FunctionCallError> {
    let args: WaitArgs = parse_arguments(&arguments)?;
    
    // Validation du timeout
    let timeout_ms = args.timeout_ms.unwrap_or(DEFAULT_WAIT_TIMEOUT_MS);
    let timeout_ms = timeout_ms.clamp(MIN_WAIT_TIMEOUT_MS, MAX_WAIT_TIMEOUT_MS);
    
    // Subscription aux status des agents
    let mut status_rxs = Vec::with_capacity(receiver_thread_ids.len());
    for id in &receiver_thread_ids {
        match session.services.agent_control.subscribe_status(*id).await {
            Ok(rx) => {
                let status = rx.borrow().clone();
                if is_final(&status) {
                    initial_final_statuses.push((*id, status));
                }
                status_rxs.push((*id, rx));
            }
            Err(CodexErr::ThreadNotFound(_)) => {
                initial_final_statuses.push((*id, AgentStatus::NotFound));
            }
            // ...
        }
    }
    
    // Attente avec timeout
    let statuses = if !initial_final_statuses.is_empty() {
        initial_final_statuses
    } else {
        let mut futures = FuturesUnordered::new();
        for (id, rx) in status_rxs {
            futures.push(wait_for_final_status(session, id, rx));
        }
        // ... attente avec deadline
    };
    
    Ok(ToolOutput::Function {
        content: serde_json::to_string(&WaitResult {
            status: statuses.into_iter().collect(),
            timed_out: statuses.is_empty(),
        })?,
        success: None,
        content_items: None,
    })
}
```

### 4.5 close_agent - Fermeture d'Agent

```rust
pub async fn handle(...) -> Result<ToolOutput, FunctionCallError> {
    let args: CloseAgentArgs = parse_arguments(&arguments)?;
    let agent_id = agent_id(&args.id)?;
    
    // Récupération du status actuel
    let status = session.services.agent_control
        .subscribe_status(agent_id).await?
        .borrow_and_update().clone();
    
    // Shutdown si pas déjà fermé
    if !matches!(status, AgentStatus::Shutdown) {
        session.services.agent_control
            .shutdown_agent(agent_id).await?;
    }
    
    Ok(ToolOutput::Function {
        content: serde_json::to_string(&CloseAgentResult { status })?,
        success: Some(true),
        content_items: None,
    })
}
```

### 4.6 États d'Agent (AgentStatus)

```rust
pub enum AgentStatus {
    PendingInit,           // En cours d'initialisation
    Running,               // En cours d'exécution
    Completed(Option<String>), // Terminé avec message optionnel
    Errored(String),       // Erreur avec message
    Shutdown,              // Arrêté proprement
    NotFound,              // Agent non trouvé
}

impl AgentStatus {
    pub fn is_final(&self) -> bool {
        matches!(self, 
            AgentStatus::Completed(_) | 
            AgentStatus::Errored(_) | 
            AgentStatus::Shutdown | 
            AgentStatus::NotFound
        )
    }
}
```

**Recommandation pour Cortex-CLI:**
1. Créer `cortex-collab/` avec les 4 handlers
2. Implémenter `AgentControl` pour la gestion d'état
3. Ajouter le support de la profondeur d'imbrication (max ~5 niveaux)
4. Émettre des événements pour le monitoring/debugging
5. Intégrer avec `cortex-agents/` existant

---

## 5. Intégrations Modèles Locaux (OSS)

### 5.1 Client Ollama - Implémentation Codex

**Note:** Cortex-CLI a déjà `cortex-ollama/` implémenté de manière similaire.

```rust
// codex-rs/ollama/src/client.rs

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
        let val = resp.json::<JsonValue>().await?;
        Ok(val.get("models")
            .and_then(|m| m.as_array())
            .map(|arr| arr.iter()
                .filter_map(|v| v.get("name").and_then(|n| n.as_str()))
                .map(str::to_string)
                .collect())
            .unwrap_or_default())
    }
    
    /// Télécharge un modèle avec streaming de progression
    pub async fn pull_model_stream(&self, model: &str) 
        -> io::Result<BoxStream<'static, PullEvent>> 
    {
        let url = format!("{}/api/pull", self.host_root);
        let resp = self.client
            .post(url)
            .json(&serde_json::json!({"model": model, "stream": true}))
            .send().await?;
        // ... stream parsing avec events
    }
    
    /// Version du serveur
    pub async fn fetch_version(&self) -> io::Result<Option<Version>> {
        let version_url = format!("{}/api/version", self.host_root);
        // ...
    }
}

/// Events de progression du pull
pub enum PullEvent {
    Status(String),
    ChunkProgress { completed: u64, total: u64, digest: String },
    Success,
    Error(String),
}
```

### 5.2 Client LMStudio - Implémentation Codex

```rust
// codex-rs/lmstudio/src/client.rs

pub struct LMStudioClient {
    client: reqwest::Client,
    base_url: String,
}

impl LMStudioClient {
    pub async fn try_from_provider(config: &Config) -> std::io::Result<Self> {
        let provider = config.model_providers.get(LMSTUDIO_OSS_PROVIDER_ID)?;
        let base_url = provider.base_url.as_ref()?;
        let client = Self { client, base_url: base_url.to_string() };
        client.check_server().await?;
        Ok(client)
    }

    pub async fn fetch_models(&self) -> io::Result<Vec<String>> {
        let url = format!("{}/models", self.base_url);
        let response = self.client.get(&url).send().await?;
        let json: serde_json::Value = response.json().await?;
        Ok(json["data"].as_array()?
            .iter()
            .filter_map(|model| model["id"].as_str())
            .map(ToString::to_string)
            .collect())
    }

    pub async fn load_model(&self, model: &str) -> io::Result<()> {
        let url = format!("{}/responses", self.base_url);
        let request_body = serde_json::json!({
            "model": model,
            "input": "",
            "max_output_tokens": 1
        });
        self.client.post(&url).json(&request_body).send().await?;
        Ok(())
    }

    pub async fn download_model(&self, model: &str) -> std::io::Result<()> {
        let lms = Self::find_lms()?;
        std::process::Command::new(&lms)
            .args(["get", "--yes", model])
            .stdout(std::process::Stdio::inherit())
            .status()?;
        Ok(())
    }
}
```

**Status Cortex:** ✅ Déjà implémenté dans `cortex-ollama/` et `cortex-lmstudio/`

---

## 6. Sandbox macOS (Seatbelt)

**Status Cortex:** ✅ Implémenté dans `cortex-sandbox/src/seatbelt.rs`

### 6.1 Comparaison des Implémentations

| Aspect | Codex | Cortex-CLI |
|--------|-------|------------|
| Génération dynamique SBPL | ✅ | ✅ |
| Protection .git/.codex | ✅ | ❌ |
| Escape SBPL injection | ✅ | ✅ |
| Validation chemins sensibles | ✅ | ✅ |
| Configuration réseau | ✅ | ✅ |

### 6.2 Fonctionnalité Manquante - Protection .git/.codex

Codex protège spécifiquement les répertoires `.git` et `.codex` dans les racines inscriptibles:

```rust
// codex-rs/core/src/seatbelt.rs

fn create_seatbelt_command_args(
    command: Vec<String>,
    sandbox_policy: &SandboxPolicy,
    sandbox_policy_cwd: &Path,
) -> Vec<String> {
    let writable_roots = sandbox_policy.get_writable_roots_with_cwd(sandbox_policy_cwd);
    
    for (index, wr) in writable_roots.iter().enumerate() {
        if wr.read_only_subpaths.is_empty() {
            // Pas de sous-chemins à exclure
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
}
```

**Recommandation:** Ajouter la protection `.git`/`.cortex` dans `cortex-sandbox/src/seatbelt.rs`

---

## 7. Network Proxy Avancé

**Status Cortex:** ❌ Non implémenté

### 7.1 Architecture Complète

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
│  │  - Gestion des connexions actives                  │  │
│  │  - Cache des politiques                            │  │
│  │  - Métriques et statistiques                       │  │
│  └────────────────────────────────────────────────────┘  │
└──────────────────────────────────────────────────────────┘
```

### 7.2 Fonctionnalités Clés

1. **Filtrage par domaine avec wildcards**
   - `*` - tout autoriser
   - `**.example.com` - apex + tous sous-domaines
   - `*.example.com` - sous-domaines uniquement
   - `example.com` - exact match

2. **Protection SSRF**
   - Blocage des IPs privées (10.x, 192.168.x, etc.)
   - Blocage des IPs de loopback
   - Blocage des plages réservées (CGNAT, TEST-NET, etc.)

3. **Modes de réseau**
   - `Full` - tout autorisé
   - `Limited` - GET/HEAD/OPTIONS uniquement
   - `Disabled` - aucun réseau

**Recommandation:** Créer `cortex-network-proxy/` basé sur l'architecture Codex

---

## 8. Shell Snapshot System

**Status Cortex:** ❌ Non implémenté

### 8.1 Concept

Capture l'état complet du shell (variables, fonctions, aliases, options) pour:
- Restauration d'environnement entre sessions
- Accélération des commandes (pas besoin de recharger .bashrc/.zshrc)
- Continuité de travail

### 8.2 Implémentation Codex

```rust
// codex-rs/core/src/shell_snapshot.rs

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShellSnapshot {
    pub path: PathBuf,
}

const SNAPSHOT_TIMEOUT: Duration = Duration::from_secs(10);
const SNAPSHOT_RETENTION: Duration = Duration::from_secs(60 * 60 * 24 * 7); // 7 jours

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
            let timer = otel_manager.start_timer("codex.shell_snapshot.duration_ms", &[]);
            let snapshot = ShellSnapshot::try_new(&codex_home, session_id, &shell).await;
            let _ = shell_snapshot_tx.send(snapshot.map(Arc::new));
        });
    }
}
```

### 8.3 Scripts de Capture par Shell

**Zsh:**
```bash
if [[ -n "$ZDOTDIR" ]]; then rc="$ZDOTDIR/.zshrc"; else rc="$HOME/.zshrc"; fi
[[ -r "$rc" ]] && . "$rc"
print '# Snapshot file'
print '# Functions'
functions
setopt | sed 's/^/setopt /'
alias -L
export -p | awk '...'
```

**Bash:**
```bash
if [ -z "$BASH_ENV" ] && [ -r "$HOME/.bashrc" ]; then . "$HOME/.bashrc"; fi
echo '# Snapshot file'
declare -f  # Functions
set -o | awk '$2=="on"{print $1}' | xargs -I{} echo "set -o {}"
alias -p
export -p | awk '...'
```

**Recommandation:** Créer `cortex-shell-snapshot/` avec support Zsh/Bash/Sh

---

## 9. ThreadManager et Gestion des Sessions

**Status Cortex:** Partiel (GUI uniquement)

### 9.1 Architecture Codex

```rust
// codex-rs/core/src/thread_manager.rs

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

### 9.2 Opérations Principales

```rust
impl ThreadManager {
    /// Créer un nouveau thread
    pub async fn start_thread(&self, config: Config) -> CodexResult<NewThread>;
    
    /// Reprendre depuis un fichier rollout
    pub async fn resume_thread_from_rollout(
        &self, config: Config, rollout_path: PathBuf,
        auth_manager: Arc<AuthManager>,
    ) -> CodexResult<NewThread>;
    
    /// Fork d'un thread existant à une position donnée
    pub async fn fork_thread(
        &self, nth_user_message: usize,
        config: Config, path: PathBuf,
    ) -> CodexResult<NewThread>;
    
    /// Supprimer et fermer tous les threads
    pub async fn remove_and_close_all_threads(&self) -> CodexResult<()>;
    
    /// S'abonner aux créations de threads
    pub fn subscribe_thread_created(&self) -> broadcast::Receiver<ThreadId>;
}
```

### 9.3 Fork avec Troncature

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

**Recommandation:** Extraire la logique de `cortex-gui/src-tauri/src/ai/thread.rs` vers un crate partagé

---

## 10. Ghost Snapshot (Undo)

**Status Cortex:** ✅ Implémenté dans `cortex-ghost/`

### Configuration Codex

```toml
[ghost_snapshot]
ignore_large_untracked_files = 1048576  # 1MB
ignore_large_untracked_dirs = 100       # fichiers
disable_warnings = false
```

---

## 11. Fonctionnalités TUI Avancées

### 11.1 Backtracking (app_backtrack.rs - 27KB)

**Status Cortex:** ❌ Non implémenté

Permet de naviguer dans l'historique de la conversation et de revenir à un état précédent.

```rust
// Fonctionnalités de backtracking
- Navigation dans l'historique des messages
- Sélection d'un point de restauration
- Fork à partir d'un message passé
- Visualisation de l'état à chaque point
```

### 11.2 Pager Overlay (pager_overlay.rs - 46KB)

**Status Cortex:** ⚠️ Partiel

Affichage plein écran pour le contenu long avec scroll, syntax highlighting, et raccourcis.

### 11.3 Resume Picker (resume_picker.rs - 57KB)

**Status Cortex:** ✅ Via cortex-resume

Interface pour sélectionner une session à reprendre avec preview et filtrage.

### 11.4 Model Migration (model_migration.rs - 18KB)

**Status Cortex:** ❌ Non implémenté

Interface pour migrer entre versions de modèles avec prompts appropriés et warnings.

### 11.5 Chat Widget Avancé (chatwidget.rs - 216KB)

**Status Cortex:** ⚠️ Implémentation plus légère

Fonctionnalités Codex:
- Markdown streaming avec syntax highlighting
- Rendu de diff côte à côte
- Wrapping de texte en direct
- Intégration éditeur externe
- Détection de paste burst (terminaux sans bracketed paste)
- Shimmer animations pendant le chargement

---

## 12. Système de Feature Flags

**Status Cortex:** ⚠️ Basique

### 12.1 Features Codex (2026)

```rust
// codex-rs/core/src/features.rs

pub enum Feature {
    // Stable
    GhostCommit,           // Système d'undo
    ShellTool,             // Outil shell par défaut

    // Experimental
    UnifiedExec,           // PTY unifié pour commandes longues
    ApplyPatchFreeform,    // Patch freeform
    WebSearchRequest,      // Recherche web live
    WebSearchCached,       // Recherche web cachée
    ExecPolicy,            // Politiques Starlark
    WindowsSandbox,        // Sandbox Windows
    WindowsSandboxElevated, // Pipeline élevé Windows
    RemoteCompaction,      // Compaction distante
    RemoteModels,          // Modèles distants
    ShellSnapshot,         // Capture état shell
    ChildAgentsMd,         // Instructions agents enfants
    PowershellUtf8,        // UTF-8 Powershell
    EnableRequestCompression, // Compression zstd
    Collab,                // Outils collaboration
    Connectors,            // ChatGPT apps
    Steer,                 // Mode steer
    CollaborationModes,    // Modes Plan/Code/Pair/Execute
    ResponsesWebsockets,   // WebSocket transport
}

pub enum Stage {
    UnderDevelopment,      // En développement
    Experimental { name, menu_description, announcement },
    Stable,                // Stable
    Deprecated,            // Déprécié
    Removed,               // Supprimé mais gardé pour compat
}
```

### 12.2 Système de Configuration

```rust
impl Features {
    pub fn from_config(
        cfg: &ConfigToml,
        config_profile: &ConfigProfile,
        overrides: FeatureOverrides,
    ) -> Self {
        let mut features = Features::with_defaults();
        
        // Appliquer legacy toggles
        base_legacy.apply(&mut features);
        
        // Appliquer features map
        if let Some(base_features) = cfg.features.as_ref() {
            features.apply_map(&base_features.entries);
        }
        
        // Appliquer profile
        if let Some(profile_features) = config_profile.features.as_ref() {
            features.apply_map(&profile_features.entries);
        }
        
        // Appliquer overrides CLI
        overrides.apply(&mut features);
        
        features
    }
}
```

**Recommandation:** Enrichir le système de features de cortex-cli avec:
- Stages (experimental, stable, deprecated)
- Menu `/experimental` dans TUI
- Métriques d'usage

---

## 13. Modes de Collaboration

**Status Cortex:** ❌ Non implémenté

### 13.1 Modes Disponibles

```rust
pub enum CollaborationModeMask {
    Plan,           // Mode planification
    Code,           // Mode codage
    PairProgramming, // Mode pair programming
    Execute,        // Mode exécution
}
```

Chaque mode ajuste:
- Les instructions système
- Les outils disponibles
- Le niveau d'approbation requis
- Le comportement de l'agent

---

## 14. Starlark Execution Policy

**Status Cortex:** ❌ Non implémenté

### 14.1 Concept

Politiques d'exécution définies en Starlark pour contrôle fin des commandes:

```starlark
# Exemple de politique
def check_command(cmd):
    if cmd.program == "rm" and "-rf" in cmd.args:
        return deny("dangerous rm command")
    if cmd.program == "curl" and not cmd.args[0].startswith("https://"):
        return deny("only HTTPS allowed")
    return allow()
```

**Localisation:** `codex-rs/execpolicy/`

---

## 15. Priorités d'Implémentation

### 🔴 Priorité 1 - Critique

| Fonctionnalité | Effort | Impact | Justification |
|---------------|--------|--------|---------------|
| Network Proxy Avancé | Élevé | Élevé | Isolation réseau fine |
| Multi-Agent Collaboration | Élevé | Élevé | Workflows complexes |

### 🟠 Priorité 2 - Important

| Fonctionnalité | Effort | Impact | Justification |
|---------------|--------|--------|---------------|
| Shell Snapshots | Moyen | Moyen | Performance et UX |
| ThreadManager CLI | Moyen | Moyen | Gestion sessions améliorée |
| Protection .git Seatbelt | Bas | Moyen | Sécurité renforcée |

### 🟡 Priorité 3 - Améliorations

| Fonctionnalité | Effort | Impact | Justification |
|---------------|--------|--------|---------------|
| TUI Backtracking | Moyen | Moyen | Navigation conversations |
| Feature Flags Avancés | Moyen | Bas | Gestion rollout |
| Starlark Exec Policy | Élevé | Moyen | Contrôle fin commandes |
| Collaboration Modes | Moyen | Moyen | UX améliorée |

### 🟢 Priorité 4 - Optionnel

| Fonctionnalité | Effort | Impact | Justification |
|---------------|--------|--------|---------------|
| Responses WebSocket | Moyen | Bas | Performance streaming |
| ChatGPT Connectors | Moyen | Bas | Intégration ChatGPT |
| Remote Compaction | Bas | Bas | Optimisation tokens |

---

## 16. Architecture Technique Détaillée

### 16.1 Schéma d'Intégration Proposé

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
│  │  ┌─────────────────────┐  ┌────────────────────────┐       │  │
│  │  │cortex-network-proxy │  │cortex-shell-snapshot   │       │  │
│  │  └─────────────────────┘  └────────────────────────┘       │  │
│  │                                                             │  │
│  │  ┌─────────────────────┐  ┌────────────────────────┐       │  │
│  │  │cortex-collab        │  │cortex-starlark-policy  │       │  │
│  │  └─────────────────────┘  └────────────────────────┘       │  │
│  └────────────────────────────────────────────────────────────┘  │
│                                                                   │
│  ┌────────────────────────────────────────────────────────────┐  │
│  │                   Crates Existants à Améliorer              │  │
│  │  ┌───────────────┐  ┌────────────────┐  ┌───────────────┐  │  │
│  │  │cortex-sandbox │  │cortex-features │  │cortex-tui     │  │  │
│  │  │(+ .git prot.) │  │(+ stages)      │  │(+ backtrack)  │  │  │
│  │  └───────────────┘  └────────────────┘  └───────────────┘  │  │
│  └────────────────────────────────────────────────────────────┘  │
└──────────────────────────────────────────────────────────────────┘
```

### 16.2 Nouvelles Dépendances Suggérées

```toml
# Cargo.toml additions

[workspace.dependencies]
# Pour Network Proxy
globset = "0.4"
hyper = { version = "1.0", features = ["server", "http1"] }
hyper-util = "0.1"

# Pour Starlark Policy
starlark = "0.13.0"

# Pour Shell Snapshot (déjà présent via autres crates)
# tokio, tempfile, etc.
```

### 16.3 Tests Recommandés

1. **Network Proxy:**
   - Test de filtrage par domaine
   - Test de protection SSRF
   - Test des modes réseau

2. **Multi-Agent:**
   - Test de profondeur d'imbrication
   - Test de timeout wait
   - Test de communication inter-agents
   - Test de fermeture propre

3. **Shell Snapshot:**
   - Test de capture Zsh/Bash/Sh
   - Test de validation de snapshot
   - Test de nettoyage automatique

4. **Seatbelt:**
   - Test de protection .git/.cortex
   - Test d'injection SBPL

---

## Conclusion

L'intégration de ces fonctionnalités de Codex dans cortex-cli permettrait:

1. **Sécurité renforcée** avec le network proxy avancé et la protection .git
2. **Workflows avancés** avec le système multi-agents complet
3. **Meilleure UX** avec shell snapshots et TUI backtracking
4. **Contrôle fin** avec les politiques Starlark
5. **Gestion sessions améliorée** avec ThreadManager partagé

### Prochaines Étapes Recommandées

1. **Court terme (1-2 semaines):**
   - Ajouter protection .git/.cortex dans seatbelt
   - Créer structure `cortex-collab/`

2. **Moyen terme (1-2 mois):**
   - Implémenter network proxy complet
   - Finaliser système multi-agents

3. **Long terme (3+ mois):**
   - Shell snapshots
   - Starlark exec policies
   - TUI backtracking

---

*Document généré à partir de l'analyse du code source OpenAI Codex (https://github.com/openai/codex)*  
*Commit analysé: HEAD du 2026-01-27*
