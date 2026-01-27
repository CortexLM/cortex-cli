# RECOMMANDATIONS - Fonctionnalités Codex à Intégrer dans Cortex-CLI

Ce document analyse en détail les fonctionnalités d'OpenAI Codex qui pourraient enrichir cortex-cli. Il fournit une documentation technique complète des implémentations existantes de Codex et des recommandations de portage.

**Dernière mise à jour:** 2026-01-27  
**Source:** Analyse du dépôt officiel OpenAI Codex (https://github.com/openai/codex)  
**Version Codex analysée:** Dernière version native (Rust Edition 2024)  
**Méthode d'analyse:** Git clone et analyse directe du code source Rust

---

## Table des Matières

1. [Vue d'Ensemble](#1-vue-densemble)
2. [Comparaison Détaillée Codex vs Cortex-CLI](#2-comparaison-détaillée-codex-vs-cortex-cli)
3. [Fonctionnalités Critiques Manquantes](#3-fonctionnalités-critiques-manquantes)
4. [Network Proxy Avancé](#4-network-proxy-avancé)
5. [Système de Collaboration Multi-Agents](#5-système-de-collaboration-multi-agents)
6. [Agent Control System](#6-agent-control-system)
7. [Shell Snapshot System](#7-shell-snapshot-system)
8. [ThreadManager et Gestion des Sessions](#8-threadmanager-et-gestion-des-sessions)
9. [TUI Backtracking System](#9-tui-backtracking-system)
10. [Système de Feature Flags](#10-système-de-feature-flags)
11. [Collaboration Modes](#11-collaboration-modes)
12. [Starlark Execution Policy](#12-starlark-execution-policy)
13. [Responses WebSocket Transport](#13-responses-websocket-transport)
14. [Connectors (Apps Integration)](#14-connectors-apps-integration)
15. [Priorités d'Implémentation](#15-priorités-dimplémentation)
16. [Architecture Technique Détaillée](#16-architecture-technique-détaillée)
17. [Résumé des Recommandations](#17-résumé-des-recommandations)

---

## 1. Vue d'Ensemble

### 1.1 Philosophie des Projets

| Aspect | OpenAI Codex | Cortex-CLI |
|--------|--------------|------------|
| **Focus** | Agent de coding léger terminal + IDE | Agent CLI modulaire |
| **Architecture** | Monorepo Cargo workspace | Monorepo Cargo workspace |
| **Langage** | Rust (Edition 2024) | Rust |
| **TUI** | Ratatui avec chatwidget avancé (216KB) | Ratatui + OpenTUI |
| **Sandbox** | macOS (Seatbelt) + Linux (Landlock) + Windows | macOS + Linux + Windows |
| **Modèles Locaux** | Ollama, LMStudio | Ollama, LMStudio |
| **Build** | Cargo + Bazel | Cargo |
| **IDE Integration** | VS Code, Cursor, Windsurf | Non |

### 1.2 Structure des Crates Codex (Analyse Janvier 2026)

```
codex-rs/                            # Workspace principal
├── core/                            # Logique métier centrale (~188KB codex.rs)
│   ├── src/
│   │   ├── codex.rs                 # Session principale
│   │   ├── thread_manager.rs        # Gestion multi-threads (19KB)
│   │   ├── shell_snapshot.rs        # Capture état shell (24KB)
│   │   ├── features.rs              # Feature flags (16KB)
│   │   ├── agent/                   # Système de contrôle agents
│   │   │   ├── control.rs           # AgentControl (complet avec tests)
│   │   │   ├── guards.rs            # Thread spawn guards (limits)
│   │   │   ├── role.rs              # AgentRole types
│   │   │   └── status.rs            # AgentStatus enum
│   │   ├── tools/handlers/
│   │   │   ├── collab.rs            # Multi-agent handlers (43KB)
│   │   │   ├── shell.rs             # Shell tool handler
│   │   │   ├── unified_exec.rs      # PTY-backed exec
│   │   │   └── ...
│   │   └── ...
├── network-proxy/                   # Proxy réseau avec politiques
│   ├── src/
│   │   ├── policy.rs                # Gestion domaines (15KB)
│   │   ├── runtime.rs               # Runtime du proxy (34KB)
│   │   ├── http_proxy.rs            # Proxy HTTP (22KB)
│   │   ├── state.rs                 # État et métriques (15KB)
│   │   └── config.rs                # Configuration (13KB)
├── tui/                             # Interface terminal avancée
│   ├── src/
│   │   ├── app.rs                   # Application principale (120KB)
│   │   ├── chatwidget.rs            # Widget chat (216KB)
│   │   ├── app_backtrack.rs         # Historique navigation (27KB)
│   │   ├── collaboration_modes.rs   # Modes Plan/Code (2KB)
│   │   └── ...
├── execpolicy/                      # Politiques d'exécution
│   ├── src/
│   │   ├── policy.rs                # Policy engine (4.5KB)
│   │   ├── rule.rs                  # Rule definitions (4.7KB)
│   │   ├── parser.rs                # Parser (8KB)
│   │   └── decision.rs              # Allow/Prompt/Forbidden
├── responses-api-proxy/             # WebSocket transport
├── app-server/                      # Serveur JSON-RPC pour IDE
├── mcp-server/                      # Mode serveur MCP
├── ollama/                          # Client Ollama
├── lmstudio/                        # Client LMStudio
└── ...
```

---

## 2. Comparaison Détaillée Codex vs Cortex-CLI

### 2.1 Fonctionnalités Équivalentes ✅

| Fonctionnalité | Codex | Cortex-CLI | Notes |
|----------------|:-----:|:----------:|-------|
| **Sandbox Linux (Landlock)** | ✅ | ✅ | Implémentations similaires |
| **Sandbox macOS (Seatbelt)** | ✅ | ✅ | Cortex a une version complète |
| **Sandbox Windows** | ✅ | ✅ | Restricted token |
| **Client Ollama** | ✅ | ✅ | `cortex-ollama/` |
| **Client LMStudio** | ✅ | ✅ | `cortex-lmstudio/` |
| **TUI Ratatui** | ✅ | ✅ | Via `cortex-tui/` |
| **MCP Server** | ✅ | ✅ | `cortex-mcp-server/` |
| **MCP Client** | ✅ | ✅ | `cortex-mcp-client/` |
| **Session Resume** | ✅ | ✅ | Via `cortex-resume/` |
| **Code Review** | ✅ | ✅ | Via `cortex-review/` |
| **Apply Patch** | ✅ | ✅ | Via `cortex-apply-patch/` |
| **Ghost/Undo** | ✅ | ✅ | Via `cortex-ghost/` |
| **Rate Limiting** | ❌ | ✅ | **Cortex uniquement** |
| **GUI Desktop** | ❌ | ✅ | **Cortex a Tauri GUI** |

### 2.2 Fonctionnalités Manquantes dans Cortex-CLI ❌

| Fonctionnalité | Codex | Cortex-CLI | Priorité | Impact |
|----------------|:-----:|:----------:|:--------:|:------:|
| **Network Proxy Avancé** | ✅ | ❌ | 🔴 Critique | Sécurité |
| **Multi-Agent Collaboration** | ✅ | ❌ | 🔴 Critique | Productivité |
| **Agent Control System** | ✅ | ❌ | 🟠 Important | Multi-agent |
| **Shell Snapshots** | ✅ | ❌ | 🟠 Important | Performance |
| **ThreadManager CLI** | ✅ | ⚠️ GUI seulement | 🟠 Important | Sessions |
| **TUI Backtracking** | ✅ | ❌ | 🟡 Utile | UX |
| **Feature Flags Avancés** | ✅ | ⚠️ Partiel | 🟡 Utile | Config |
| **ExecPolicy (Allow/Prompt/Forbid)** | ✅ | ❌ | 🟡 Utile | Sécurité |
| **Collaboration Modes** | ✅ | ❌ | 🟡 Utile | UX |
| **Responses WebSockets** | ✅ | ❌ | 🟢 Optionnel | Transport |
| **Connectors (Apps)** | ✅ | ❌ | 🟢 Optionnel | Intégrations |
| **Steer Mode** | ✅ | ❌ | 🟢 Optionnel | UX |

---

## 3. Fonctionnalités Critiques Manquantes

Les deux fonctionnalités les plus critiques manquantes dans Cortex-CLI sont:

1. **Network Proxy Avancé** - Contrôle fin du trafic réseau avec protection SSRF complète
2. **Multi-Agent Collaboration** - Système complet pour orchestrer plusieurs agents en parallèle

Ces deux systèmes sont décrits en détail dans les sections suivantes.

---

## 4. Network Proxy Avancé

**Statut dans Cortex-CLI:** ❌ Non implémenté  
**Impact:** Pas de contrôle fin du trafic réseau des agents  
**Localisation Codex:** `codex-rs/network-proxy/`

### 4.1 Architecture du Module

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

### 4.2 Implémentation - Host Validation (policy.rs)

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

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Returns true if the host is a loopback hostname or IP literal.
pub fn is_loopback_host(host: &Host) -> bool {
    let host = host.as_str();
    let host = host.split_once('%').map(|(ip, _)| ip).unwrap_or(host);
    if host == "localhost" {
        return true;
    }
    if let Ok(ip) = host.parse::<IpAddr>() {
        return ip.is_loopback();
    }
    false
}

/// Vérifie si une IP est non-publique (protection SSRF complète)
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
        || ipv4_in_cidr(ip, [0, 0, 0, 0], 8)       // "this network" (RFC 1122)
        || ipv4_in_cidr(ip, [100, 64, 0, 0], 10)   // CGNAT (RFC 6598)
        || ipv4_in_cidr(ip, [192, 0, 0, 0], 24)    // IETF Protocol (RFC 6890)
        || ipv4_in_cidr(ip, [192, 0, 2, 0], 24)    // TEST-NET-1 (RFC 5737)
        || ipv4_in_cidr(ip, [198, 18, 0, 0], 15)   // Benchmarking (RFC 2544)
        || ipv4_in_cidr(ip, [198, 51, 100, 0], 24) // TEST-NET-2 (RFC 5737)
        || ipv4_in_cidr(ip, [203, 0, 113, 0], 24)  // TEST-NET-3 (RFC 5737)
        || ipv4_in_cidr(ip, [240, 0, 0, 0], 4)     // Reserved (RFC 6890)
}

fn ipv4_in_cidr(ip: Ipv4Addr, base: [u8; 4], prefix: u8) -> bool {
    let ip = u32::from(ip);
    let base = u32::from(Ipv4Addr::from(base));
    let mask = if prefix == 0 { 0 } else { u32::MAX << (32 - prefix) };
    (ip & mask) == (base & mask)
}

fn is_non_public_ipv6(ip: Ipv6Addr) -> bool {
    if let Some(v4) = ip.to_ipv4() {
        return is_non_public_ipv4(v4) || ip.is_loopback();
    }
    ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_multicast()
        || ip.is_unique_local()      // fc00::/7 (RFC 4193)
        || ip.is_unicast_link_local() // fe80::/10
}
```

### 4.3 Domain Pattern Matching

```rust
/// Domain patterns pour contrôle d'accès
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

/// Compile patterns vers GlobSet pour matching performant
pub(crate) fn compile_globset(patterns: &[String]) -> Result<GlobSet> {
    let mut builder = GlobSetBuilder::new();
    let mut seen = HashSet::new();
    for pattern in patterns {
        let pattern = normalize_pattern(pattern);
        for candidate in expand_domain_pattern(&pattern) {
            if !seen.insert(candidate.clone()) {
                continue;
            }
            let glob = GlobBuilder::new(&candidate)
                .case_insensitive(true)
                .build()
                .with_context(|| format!("invalid glob pattern: {candidate}"))?;
            builder.add(glob);
        }
    }
    Ok(builder.build()?)
}
```

### 4.4 Network Mode Configuration

```rust
// codex-rs/network-proxy/src/config.rs

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NetworkMode {
    /// All HTTP methods allowed
    Full,
    /// Only safe methods (GET, HEAD, OPTIONS) allowed
    Limited,
    /// No network access
    Disabled,
}

impl NetworkMode {
    pub fn allows_method(&self, method: &str) -> bool {
        match self {
            NetworkMode::Full => true,
            NetworkMode::Limited => matches!(
                method.to_uppercase().as_str(), 
                "GET" | "HEAD" | "OPTIONS"
            ),
            NetworkMode::Disabled => false,
        }
    }
}
```

### 4.5 Runtime State Management (runtime.rs)

```rust
// codex-rs/network-proxy/src/runtime.rs

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostBlockDecision {
    Allowed,
    Blocked(HostBlockReason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostBlockReason {
    Denied,           // Explicitement refusé
    NotAllowed,       // Pas dans la liste d'autorisation
    NotAllowedLocal,  // Adresse locale/privée bloquée
}

impl NetworkProxyState {
    pub async fn host_blocked(&self, host: &str, port: u16) -> Result<HostBlockDecision> {
        // Order matters pour la sécurité:
        //  1) explicit deny always wins
        //  2) local/private networking is opt-in (defense-in-depth)
        //  3) allowlist is enforced when configured
        
        if deny_set.is_match(host_str) {
            return Ok(HostBlockDecision::Blocked(HostBlockReason::Denied));
        }

        // DNS rebinding protection
        if !allow_local_binding && host_resolves_to_non_public_ip(host_str, port).await {
            return Ok(HostBlockDecision::Blocked(HostBlockReason::NotAllowedLocal));
        }

        if allowed_domains_empty || !is_allowlisted {
            Ok(HostBlockDecision::Blocked(HostBlockReason::NotAllowed))
        } else {
            Ok(HostBlockDecision::Allowed)
        }
    }
}
```

### 4.6 Configuration TOML

```toml
[network_proxy]
enabled = true
proxy_url = "http://127.0.0.1:3128"
admin_url = "http://127.0.0.1:8080"
allow_upstream_proxy = false
dangerously_allow_non_loopback_proxy = false
dangerously_allow_non_loopback_admin = false
mode = "limited" # "full", "limited", "disabled"

[network_proxy.policy]
allowed_domains = ["*.openai.com", "**.github.com"]
denied_domains = ["evil.example", "*.malware.com"]
allow_local_binding = false
allow_unix_sockets = ["/tmp/example.sock"]
```

### 4.7 Recommandation d'Implémentation pour Cortex

**Créer `cortex-network-proxy/` avec:**

1. **Policy Engine:**
   - Système de patterns de domaines (wildcards `*`, `**`)
   - Protection SSRF complète (validation IPs non-publiques RFC)
   - GlobSet pour matching efficace (globset crate)

2. **Runtime:**
   - Proxy HTTP/HTTPS transparent
   - Modes réseau (Full, Limited, Disabled)
   - Logging des requêtes bloquées avec métriques

3. **Configuration:**
   ```rust
   pub struct NetworkProxyConfig {
       pub allowed_domains: Vec<String>,
       pub denied_domains: Vec<String>,
       pub allow_local_binding: bool,
       pub allow_unix_sockets: Vec<String>,
       pub mode: NetworkMode,
   }
   ```

---

## 5. Système de Collaboration Multi-Agents

**Statut dans Cortex-CLI:** ❌ Non implémenté  
**Localisation Codex:** `core/src/tools/handlers/collab.rs` (43KB)

### 5.1 Vue d'Ensemble

Le système multi-agent permet à un agent principal (orchestrateur) de:
- Créer des agents enfants pour déléguer des sous-tâches
- Communiquer avec les agents enfants via messages
- Attendre la complétion des tâches avec timeout
- Fermer proprement les agents

### 5.2 Outils de Collaboration

```rust
// codex-rs/core/src/tools/handlers/collab.rs

pub struct CollabHandler;

impl ToolHandler for CollabHandler {
    async fn handle(&self, invocation: ToolInvocation) -> Result<ToolOutput, FunctionCallError> {
        match tool_name.as_str() {
            "spawn_agent" => spawn::handle(session, turn, call_id, arguments).await,
            "send_input" => send_input::handle(session, turn, call_id, arguments).await,
            "wait" => wait::handle(session, turn, call_id, arguments).await,
            "close_agent" => close_agent::handle(session, turn, call_id, arguments).await,
            other => Err(FunctionCallError::RespondToModel(
                format!("unsupported collab tool {other}")
            )),
        }
    }
}
```

### 5.3 spawn_agent - Création d'Agents Enfants

```rust
// Constantes de profondeur max pour éviter la récursion infinie
pub(crate) const MAX_THREAD_SPAWN_DEPTH: i32 = 1; // Profondeur 0 = initial, 1 = premier enfant

#[derive(Debug, Deserialize)]
struct SpawnAgentArgs {
    message: String,
    agent_type: Option<AgentRole>,  // Default, Planner, Coder, etc.
}

#[derive(Debug, Serialize)]
struct SpawnAgentResult {
    agent_id: String,
}

pub async fn handle(...) -> Result<ToolOutput, FunctionCallError> {
    let args: SpawnAgentArgs = parse_arguments(&arguments)?;
    let agent_role = args.agent_type.unwrap_or(AgentRole::Default);
    let prompt = args.message;
    
    // Validation du prompt
    if prompt.trim().is_empty() {
        return Err(FunctionCallError::RespondToModel(
            "Empty message can't be sent to an agent".to_string(),
        ));
    }
    
    // Vérification de la profondeur d'imbrication
    let session_source = turn.client.get_session_source();
    let child_depth = next_thread_spawn_depth(&session_source);
    if exceeds_thread_spawn_depth_limit(child_depth) {
        return Err(FunctionCallError::RespondToModel(
            "Agent depth limit reached. Solve the task yourself.".to_string(),
        ));
    }
    
    // Création de la configuration pour le nouvel agent
    let mut config = build_agent_spawn_config(
        &session.get_base_instructions().await, 
        turn.as_ref(), 
        child_depth
    )?;
    agent_role.apply_to_config(&mut config)?;
    
    // Spawn du nouvel agent via AgentControl
    let result = session.services.agent_control
        .spawn_agent(
            config, 
            prompt.clone(), 
            Some(SessionSource::SubAgent(SubAgentSource::ThreadSpawn {
                parent_thread_id: session.conversation_id,
                depth: child_depth,
            }))
        ).await;
    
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

### 5.4 send_input - Communication Inter-Agents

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
    
    // Validation
    if prompt.trim().is_empty() {
        return Err(FunctionCallError::RespondToModel(
            "Empty message can't be sent to an agent".to_string(),
        ));
    }
    
    // Option d'interruption avant envoi
    if args.interrupt {
        session.services.agent_control
            .interrupt_agent(receiver_thread_id)
            .await?;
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

### 5.5 wait - Attente de Complétion avec Timeout

```rust
// Constantes de timeout
pub(crate) const MIN_WAIT_TIMEOUT_MS: i64 = 10_000;    // 10 secondes minimum (anti-polling)
pub(crate) const DEFAULT_WAIT_TIMEOUT_MS: i64 = 30_000; // 30 secondes par défaut
pub(crate) const MAX_WAIT_TIMEOUT_MS: i64 = 300_000;   // 5 minutes maximum

#[derive(Debug, Deserialize)]
struct WaitArgs {
    ids: Vec<String>,        // IDs des agents à surveiller
    timeout_ms: Option<i64>, // Timeout optionnel
}

#[derive(Debug, Serialize)]
struct WaitResult {
    status: HashMap<ThreadId, AgentStatus>,
    timed_out: bool,
}

pub async fn handle(...) -> Result<ToolOutput, FunctionCallError> {
    let args: WaitArgs = parse_arguments(&arguments)?;
    
    // Validation des IDs
    if args.ids.is_empty() {
        return Err(FunctionCallError::RespondToModel(
            "ids must be non-empty".to_owned(),
        ));
    }
    
    // Validation et clamping du timeout
    let timeout_ms = args.timeout_ms.unwrap_or(DEFAULT_WAIT_TIMEOUT_MS);
    let timeout_ms = match timeout_ms {
        ms if ms <= 0 => {
            return Err(FunctionCallError::RespondToModel(
                "timeout_ms must be greater than zero".to_owned(),
            ));
        }
        ms => ms.clamp(MIN_WAIT_TIMEOUT_MS, MAX_WAIT_TIMEOUT_MS),
    };
    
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
    
    // Attente avec timeout via FuturesUnordered
    let mut futures = FuturesUnordered::new();
    for (id, rx) in status_rxs.into_iter() {
        futures.push(wait_for_final_status(session.clone(), id, rx));
    }
    
    let deadline = Instant::now() + Duration::from_millis(timeout_ms as u64);
    // ... wait logic avec timeout_at ...
    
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

### 5.6 close_agent - Fermeture d'Agent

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

### 5.7 États d'Agent (AgentStatus)

```rust
pub enum AgentStatus {
    PendingInit,               // En cours d'initialisation
    Running,                   // En cours d'exécution
    Completed(Option<String>), // Terminé avec message optionnel
    Errored(String),           // Erreur avec message
    Shutdown,                  // Arrêté proprement
    NotFound,                  // Agent non trouvé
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

---

## 6. Agent Control System

**Statut dans Cortex-CLI:** ❌ Non implémenté  
**Localisation Codex:** `core/src/agent/control.rs`

### 6.1 Architecture

```rust
/// Control-plane handle for multi-agent operations.
/// Shared per "user session" pour que les guards soient scoped par session.
#[derive(Clone, Default)]
pub(crate) struct AgentControl {
    /// Weak handle back to the global thread registry/state.
    /// Weak pour éviter les cycles de référence.
    manager: Weak<ThreadManagerState>,
    state: Arc<Guards>,
}

impl AgentControl {
    pub(crate) fn new(manager: Weak<ThreadManagerState>) -> Self;
    
    /// Spawn a new agent thread and submit the initial prompt.
    pub(crate) async fn spawn_agent(
        &self,
        config: Config,
        prompt: String,
        session_source: Option<SessionSource>,
    ) -> CodexResult<ThreadId>;
    
    /// Send a user prompt to an existing agent thread.
    pub(crate) async fn send_prompt(
        &self,
        agent_id: ThreadId,
        prompt: String,
    ) -> CodexResult<String>;
    
    /// Interrupt the current task for an existing agent thread.
    pub(crate) async fn interrupt_agent(&self, agent_id: ThreadId) -> CodexResult<String>;
    
    /// Submit a shutdown request to an existing agent thread.
    pub(crate) async fn shutdown_agent(&self, agent_id: ThreadId) -> CodexResult<String>;
    
    /// Fetch the last known status for agent_id.
    pub(crate) async fn get_status(&self, agent_id: ThreadId) -> AgentStatus;
    
    /// Subscribe to status updates for agent_id (watch channel).
    pub(crate) async fn subscribe_status(
        &self,
        agent_id: ThreadId,
    ) -> CodexResult<watch::Receiver<AgentStatus>>;
}
```

### 6.2 Guards pour Limites de Threads

```rust
// core/src/agent/guards.rs

/// Limits on multi-agent capabilities per user session
#[derive(Default)]
pub(crate) struct Guards {
    threads_set: Mutex<HashSet<ThreadId>>,
    total_count: AtomicUsize,
}

pub(crate) const MAX_THREAD_SPAWN_DEPTH: i32 = 1;

pub(crate) fn exceeds_thread_spawn_depth_limit(depth: i32) -> bool {
    depth > MAX_THREAD_SPAWN_DEPTH
}

pub(crate) fn next_thread_spawn_depth(session_source: &SessionSource) -> i32 {
    match session_source {
        SessionSource::SubAgent(SubAgentSource::ThreadSpawn { depth, .. }) => depth + 1,
        _ => 1,
    }
}

impl Guards {
    /// Reserve a spawn slot, returning a RAII guard
    pub(crate) fn reserve_spawn_slot(
        self: &Arc<Self>,
        max_threads: Option<usize>,
    ) -> Result<SpawnReservation>;
    
    pub(crate) fn release_spawned_thread(&self, thread_id: ThreadId);
}

/// RAII guard for spawn slot reservation
pub(crate) struct SpawnReservation {
    state: Arc<Guards>,
    active: bool,
}

impl SpawnReservation {
    pub(crate) fn commit(mut self, thread_id: ThreadId) {
        self.state.register_spawned_thread(thread_id);
        self.active = false;
    }
}

impl Drop for SpawnReservation {
    fn drop(&mut self) {
        if self.active {
            // Release slot if not committed
            self.state.total_count.fetch_sub(1, Ordering::AcqRel);
        }
    }
}
```

---

## 7. Shell Snapshot System

**Statut dans Cortex-CLI:** ❌ Non implémenté  
**Localisation Codex:** `core/src/shell_snapshot.rs` (24KB)

### 7.1 Concept

Capture l'état complet du shell (variables, fonctions, aliases, options) pour:
- Restauration d'environnement entre commandes
- Éviter le rechargement de `.bashrc`/`.zshrc` à chaque commande
- Performance améliorée pour les sessions longues

### 7.2 Implémentation Core

```rust
// codex-rs/core/src/shell_snapshot.rs

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShellSnapshot {
    pub path: PathBuf,
}

const SNAPSHOT_TIMEOUT: Duration = Duration::from_secs(10);
const SNAPSHOT_RETENTION: Duration = Duration::from_secs(60 * 60 * 24 * 7); // 7 jours
const SNAPSHOT_DIR: &str = "shell_snapshots";
const EXCLUDED_EXPORT_VARS: &[&str] = &["PWD", "OLDPWD"];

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
            let success = if snapshot.is_some() { "true" } else { "false" };
            otel_manager.counter("codex.shell_snapshot", 1, &[("success", success)]);
            let _ = shell_snapshot_tx.send(snapshot.map(Arc::new));
        });
    }
}

impl Drop for ShellSnapshot {
    fn drop(&mut self) {
        // Auto-suppression du fichier snapshot
        if let Err(err) = std::fs::remove_file(&self.path) {
            tracing::warn!("Failed to delete shell snapshot: {err:?}");
        }
    }
}
```

### 7.3 Scripts de Capture par Shell

**Zsh:**
```bash
if [[ -n "$ZDOTDIR" ]]; then rc="$ZDOTDIR/.zshrc"; else rc="$HOME/.zshrc"; fi
[[ -r "$rc" ]] && . "$rc"
print '# Snapshot file'
print '# Unset all aliases to avoid conflicts with functions'
print 'unalias -a 2>/dev/null || true'
print '# Functions'
functions
setopt | sed 's/^/setopt /'
alias -L
export -p | awk '...'  # Filtered exports (exclu PWD, OLDPWD)
```

**Bash:**
```bash
if [ -z "$BASH_ENV" ] && [ -r "$HOME/.bashrc" ]; then . "$HOME/.bashrc"; fi
echo '# Snapshot file'
echo '# Functions'
declare -f
bash_opts=$(set -o | awk '$2=="on"{print $1}')
printf 'set -o %s\n' $bash_opts
alias -p
export -p | awk '...'  # Filtered exports
```

### 7.4 Nettoyage Automatique

```rust
/// Removes shell snapshots that either lack a matching session rollout file or
/// whose rollouts have not been updated within the retention window.
pub async fn cleanup_stale_snapshots(
    codex_home: &Path, 
    active_session_id: ThreadId
) -> Result<()> {
    // ... Scans snapshot directory ...
    if now.duration_since(modified).ok()
        .is_some_and(|age| age >= SNAPSHOT_RETENTION)
    {
        remove_snapshot_file(&path).await;
    }
}
```

---

## 8. ThreadManager et Gestion des Sessions

**Statut dans Cortex-CLI:** Partiel (GUI uniquement via `cortex-gui/`)  
**Localisation Codex:** `core/src/thread_manager.rs` (19KB)

### 8.1 Architecture

```rust
pub struct ThreadManager {
    state: Arc<ThreadManagerState>,
}

pub(crate) struct ThreadManagerState {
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
    
    /// Créer avec outils dynamiques
    pub async fn start_thread_with_tools(
        &self,
        config: Config,
        dynamic_tools: Vec<DynamicToolSpec>,
    ) -> CodexResult<NewThread>;
    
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
        nth_user_message: usize,
        config: Config, 
        path: PathBuf,
    ) -> CodexResult<NewThread>;
    
    /// Supprimer et fermer tous les threads
    pub async fn remove_and_close_all_threads(&self) -> CodexResult<()>;
    
    /// S'abonner aux créations de threads
    pub fn subscribe_thread_created(&self) -> broadcast::Receiver<ThreadId>;
    
    /// Lister les modèles disponibles
    pub async fn list_models(&self, config: &Config, refresh: RefreshStrategy) -> Vec<ModelPreset>;
    
    /// Agent control pour multi-agent
    pub(crate) fn agent_control(&self) -> AgentControl;
}
```

### 8.3 NewThread Structure

```rust
/// Represents a newly created thread with first event
pub struct NewThread {
    pub thread_id: ThreadId,
    pub thread: Arc<CodexThread>,
    pub session_configured: SessionConfiguredEvent,
}
```

---

## 9. TUI Backtracking System

**Statut dans Cortex-CLI:** ❌ Non implémenté  
**Localisation Codex:** `tui/src/app_backtrack.rs` (27KB)

### 9.1 Concept

Permet de naviguer dans l'historique de la conversation et de revenir à un état précédent (undo granulaire par message utilisateur).

### 9.2 État du Backtracking

```rust
#[derive(Default)]
pub(crate) struct BacktrackState {
    /// True when Esc has primed backtrack mode
    pub(crate) primed: bool,
    
    /// Session id of the base thread
    pub(crate) base_id: Option<ThreadId>,
    
    /// Index of the currently highlighted user message
    pub(crate) nth_user_message: usize,
    
    /// True when transcript overlay shows backtrack preview
    pub(crate) overlay_preview_active: bool,
    
    /// Pending rollback awaiting confirmation
    pub(crate) pending_rollback: Option<PendingBacktrackRollback>,
}

#[derive(Debug, Clone)]
pub(crate) struct BacktrackSelection {
    pub(crate) nth_user_message: usize,
    pub(crate) prefill: String,
    pub(crate) text_elements: Vec<TextElement>,
    pub(crate) local_image_paths: Vec<PathBuf>,
}
```

### 9.3 Navigation Clavier

| Touche | Action |
|--------|--------|
| `Esc` (1x) | Prime le mode backtrack, affiche hint |
| `Esc` (2x) | Ouvre l'overlay transcript avec sélection |
| `←` / `Esc` | Sélectionne le message précédent |
| `→` | Sélectionne le message suivant |
| `Enter` | Confirme le rollback |

### 9.4 Rollback Flow

```rust
impl App {
    pub(crate) fn apply_backtrack_rollback(&mut self, selection: BacktrackSelection) {
        let user_total = user_count(&self.transcript_cells);
        if user_total == 0 {
            return;
        }

        // Block additional backtrack submissions until core responds
        if self.backtrack.pending_rollback.is_some() {
            self.chat_widget.add_error_message(
                "Backtrack rollback already in progress.".to_string()
            );
            return;
        }

        let num_turns = user_total.saturating_sub(selection.nth_user_message);
        let num_turns = u32::try_from(num_turns).unwrap_or(u32::MAX);
        
        // Submit rollback operation to core
        self.chat_widget.submit_op(Op::ThreadRollback { num_turns });
        
        // Prefill composer with selected message
        self.chat_widget.set_composer_text(
            selection.prefill, 
            selection.text_elements, 
            selection.local_image_paths
        );
    }
}
```

---

## 10. Système de Feature Flags

**Statut dans Cortex-CLI:** ⚠️ Partiel  
**Localisation Codex:** `core/src/features.rs` (16KB)

### 10.1 Stages des Features

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// Still under development, not for external use
    UnderDevelopment,
    /// Available through /experimental menu
    Experimental {
        name: &'static str,
        menu_description: &'static str,
        announcement: &'static str,
    },
    /// Stable feature
    Stable,
    /// Deprecated feature
    Deprecated,
    /// Removed but kept for compatibility
    Removed,
}
```

### 10.2 Définition des Features (Janvier 2026)

```rust
pub enum Feature {
    // Stable
    GhostCommit,              // Create ghost commit at each turn
    ShellTool,                // Enable default shell tool
    WebSearchRequest,         // Allow live web searches

    // Experimental (visible in /experimental menu)
    UnifiedExec,              // PTY-backed exec tool
    ShellSnapshot,            // Shell environment snapshotting
    Steer,                    // Enter submits immediately
    PowershellUtf8,           // UTF-8 output in Powershell
    
    // Under Development
    ApplyPatchFreeform,       // Freeform apply_patch tool
    WebSearchCached,          // Cached web searches
    ExecPolicy,               // Shell/unified exec policy enforcement
    WindowsSandbox,           // Windows restricted token sandbox
    WindowsSandboxElevated,   // Elevated Windows sandbox pipeline
    RemoteCompaction,         // Remote compaction (ChatGPT auth only)
    RemoteModels,             // Refresh remote models list
    ChildAgentsMd,            // Append AGENTS.md to instructions
    EnableRequestCompression, // Zstd request compression
    Collab,                   // Multi-agent collaboration
    Connectors,               // Apps integration
    CollaborationModes,       // Plan/Code/Pair/Execute modes
    ResponsesWebsockets,      // WebSocket transport for OpenAI
}
```

### 10.3 Spécifications des Features

```rust
pub const FEATURES: &[FeatureSpec] = &[
    FeatureSpec {
        id: Feature::UnifiedExec,
        key: "unified_exec",
        stage: Stage::Experimental {
            name: "Background terminal",
            menu_description: "Run long-running terminal commands in background.",
            announcement: "NEW! Try Background terminals. Enable in /experimental!",
        },
        default_enabled: false,
    },
    FeatureSpec {
        id: Feature::ShellSnapshot,
        key: "shell_snapshot",
        stage: Stage::Experimental {
            name: "Shell snapshot",
            menu_description: "Snapshot shell to avoid re-running login scripts.",
            announcement: "NEW! Shell snapshotting for faster Codex. Enable in /experimental!",
        },
        default_enabled: false,
    },
    FeatureSpec {
        id: Feature::Collab,
        key: "collab",
        stage: Stage::UnderDevelopment,
        default_enabled: false,
    },
    // ...
];
```

### 10.4 Configuration et Application

```rust
impl Features {
    pub fn from_config(
        cfg: &ConfigToml,
        config_profile: &ConfigProfile,
        overrides: FeatureOverrides,
    ) -> Self {
        let mut features = Features::with_defaults();
        
        // Apply legacy toggles
        base_legacy.apply(&mut features);
        
        // Apply features map from config
        if let Some(base_features) = cfg.features.as_ref() {
            features.apply_map(&base_features.entries);
        }
        
        // Apply profile-specific features
        if let Some(profile_features) = config_profile.features.as_ref() {
            features.apply_map(&profile_features.entries);
        }
        
        // Apply CLI overrides
        overrides.apply(&mut features);
        
        features
    }
    
    pub fn emit_metrics(&self, otel: &OtelManager) {
        for feature in FEATURES {
            if self.enabled(feature.id) != feature.default_enabled {
                otel.counter(
                    "codex.feature.state",
                    1,
                    &[("feature", feature.key), ("value", &self.enabled(feature.id).to_string())],
                );
            }
        }
    }
}
```

---

## 11. Collaboration Modes

**Statut dans Cortex-CLI:** ❌ Non implémenté  
**Localisation Codex:** `tui/src/collaboration_modes.rs` (2KB)

### 11.1 Modes Disponibles

```rust
pub enum ModeKind {
    Plan,            // Mode planification (lecture seule, no code changes)
    Code,            // Mode codage (default) - écriture
    PairProgramming, // Mode pair programming (interactif)
    Execute,         // Mode exécution directe
}
```

### 11.2 CollaborationModeMask

```rust
pub struct CollaborationModeMask {
    pub mode: Option<ModeKind>,
    // Configuration pour le mode spécifique
}
```

### 11.3 Helpers TUI

```rust
/// Get presets filtered for TUI (only Plan and Code modes)
pub(crate) fn presets_for_tui(models_manager: &ModelsManager) -> Vec<CollaborationModeMask> {
    models_manager
        .list_collaboration_modes()
        .into_iter()
        .filter(|mask| mask.mode.is_some_and(is_tui_mode))
        .collect()
}

/// Cycle to the next collaboration mode preset
pub(crate) fn next_mask(
    models_manager: &ModelsManager,
    current: Option<&CollaborationModeMask>,
) -> Option<CollaborationModeMask> {
    let presets = filtered_presets(models_manager);
    let current_kind = current.and_then(|mask| mask.mode);
    let next_index = presets
        .iter()
        .position(|mask| mask.mode == current_kind)
        .map_or(0, |idx| (idx + 1) % presets.len());
    presets.get(next_index).cloned()
}
```

---

## 12. Starlark Execution Policy

**Statut dans Cortex-CLI:** ❌ Non implémenté  
**Localisation Codex:** `execpolicy/src/`

### 12.1 Architecture

```rust
// execpolicy/src/policy.rs

pub struct Policy {
    rules_by_program: MultiMap<String, RuleRef>,
}

impl Policy {
    pub fn check<F>(&self, cmd: &[String], heuristics_fallback: &F) -> Evaluation
    where
        F: Fn(&[String]) -> Decision,
    {
        let matched_rules = self.matches_for_command(cmd, Some(heuristics_fallback));
        Evaluation::from_matches(matched_rules)
    }
    
    pub fn add_prefix_rule(&mut self, prefix: &[String], decision: Decision) -> Result<()>;
    
    pub fn check_multiple<Commands, F>(&self, commands: Commands, heuristics: &F) -> Evaluation;
}
```

### 12.2 Décisions

```rust
// execpolicy/src/decision.rs

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub enum Decision {
    /// Command may run without further approval.
    Allow,
    /// Request explicit user approval; rejected with approval_policy="never".
    Prompt,
    /// Command is blocked without further consideration.
    Forbidden,
}

impl Decision {
    pub fn parse(raw: &str) -> Result<Self> {
        match raw {
            "allow" => Ok(Self::Allow),
            "prompt" => Ok(Self::Prompt),
            "forbidden" => Ok(Self::Forbidden),
            other => Err(Error::InvalidDecision(other.to_string())),
        }
    }
}
```

### 12.3 Rule Matching

```rust
// execpolicy/src/rule.rs

pub enum PatternToken {
    Single(String),      // Token fixe
    Alts(Vec<String>),   // Plusieurs alternatives
}

pub struct PrefixPattern {
    pub first: Arc<str>,
    pub rest: Arc<[PatternToken]>,
}

pub struct PrefixRule {
    pub pattern: PrefixPattern,
    pub decision: Decision,
    pub justification: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum RuleMatch {
    PrefixRuleMatch {
        matched_prefix: Vec<String>,
        decision: Decision,
        justification: Option<String>,
    },
    HeuristicsRuleMatch {
        command: Vec<String>,
        decision: Decision,
    },
}
```

### 12.4 Evaluation Result

```rust
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Evaluation {
    pub decision: Decision,
    pub matched_rules: Vec<RuleMatch>,
}

impl Evaluation {
    pub fn is_match(&self) -> bool {
        self.matched_rules
            .iter()
            .any(|rule_match| !matches!(rule_match, RuleMatch::HeuristicsRuleMatch { .. }))
    }
}
```

---

## 13. Responses WebSocket Transport

**Statut dans Cortex-CLI:** ❌ Non implémenté  
**Localisation Codex:** `responses-api-proxy/`

### 13.1 Concept

Transport WebSocket pour l'API OpenAI Responses comme alternative au streaming SSE. Offre:
- Latence réduite pour connexions persistantes
- Multiplexage potentiel de requêtes
- Meilleure gestion des déconnexions

### 13.2 Feature Flag

```rust
FeatureSpec {
    id: Feature::ResponsesWebsockets,
    key: "responses_websockets",
    stage: Stage::UnderDevelopment,
    default_enabled: false,
}
```

---

## 14. Connectors (Apps Integration)

**Statut dans Cortex-CLI:** ❌ Non implémenté  
**Localisation Codex:** Feature flag `Connectors`

### 14.1 Concept

Système d'intégration avec des applications tierces (apps/connectors) pour étendre les capacités de l'agent.

```rust
FeatureSpec {
    id: Feature::Connectors,
    key: "connectors",
    stage: Stage::UnderDevelopment,
    default_enabled: false,
}
```

---

## 15. Priorités d'Implémentation

### 🔴 Priorité 1 - Critique

| Fonctionnalité | Effort | Impact | Crate à Créer |
|---------------|--------|--------|---------------|
| **Network Proxy Avancé** | Élevé | Élevé | `cortex-network-proxy/` |
| **Multi-Agent Collaboration** | Élevé | Élevé | `cortex-collab/` |
| **Agent Control System** | Moyen | Élevé | Intégrer dans `cortex-agents/` |

### 🟠 Priorité 2 - Important

| Fonctionnalité | Effort | Impact | Notes |
|---------------|--------|--------|-------|
| **Shell Snapshots** | Moyen | Moyen | `cortex-shell-snapshot/` |
| **ThreadManager CLI** | Moyen | Moyen | Extraire de `cortex-gui/` |

### 🟡 Priorité 3 - Améliorations

| Fonctionnalité | Effort | Impact | Notes |
|---------------|--------|--------|-------|
| **TUI Backtracking** | Moyen | Moyen | Ajouter à `cortex-tui/` |
| **Feature Flags Avancés** | Moyen | Bas | Enrichir système existant |
| **ExecPolicy (Allow/Prompt/Forbid)** | Élevé | Moyen | `cortex-execpolicy/` |
| **Collaboration Modes** | Moyen | Moyen | Plan/Code/Pair/Execute |

### 🟢 Priorité 4 - Optionnel

| Fonctionnalité | Effort | Impact |
|---------------|--------|--------|
| Responses WebSocket | Moyen | Bas |
| Connectors (Apps) | Élevé | Moyen |
| Steer Mode | Bas | Bas |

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
│  │  │cortex-collab        │  │cortex-execpolicy       │       │  │
│  │  └─────────────────────┘  └────────────────────────┘       │  │
│  └────────────────────────────────────────────────────────────┘  │
│                                                                   │
│  ┌────────────────────────────────────────────────────────────┐  │
│  │                   Crates Existants à Améliorer              │  │
│  │  ┌───────────────┐  ┌────────────────┐  ┌───────────────┐  │  │
│  │  │cortex-tui     │  │cortex-agents   │  │cortex-sandbox │  │  │
│  │  │(+ backtrack)  │  │(+ control)     │  │               │  │  │
│  │  └───────────────┘  └────────────────┘  └───────────────┘  │  │
│  └────────────────────────────────────────────────────────────┘  │
└──────────────────────────────────────────────────────────────────┘
```

### 16.2 Dépendances Suggérées

```toml
# Cargo.toml - Nouvelles dépendances workspace

[workspace.dependencies]
# Pour Network Proxy
globset = "0.4"
hyper = { version = "1.0", features = ["server", "http1"] }
hyper-util = "0.1"

# Pour ExecPolicy
multimap = "0.10.0"

# Pour Shell Snapshot (déjà présent via tokio)
tokio = { version = "1", features = ["process", "fs"] }
```

### 16.3 Tests Recommandés

**Network Proxy:**
- Test filtrage par pattern de domaine (`*.example.com`, `**.example.com`)
- Test protection SSRF (IPs privées RFC, loopback, CGNAT, TEST-NET)
- Test modes réseau (Full/Limited/Disabled)
- Test DNS rebinding protection

**Multi-Agent:**
- Test profondeur d'imbrication (max 1 niveau par défaut)
- Test timeout wait (min 10s, max 5min, clamping)
- Test communication inter-agents (send_input avec/sans interrupt)
- Test fermeture propre (shutdown)
- Test guards pour limites de threads (SpawnReservation RAII)
- Test status subscription (watch channel)

**Shell Snapshot:**
- Test capture Zsh/Bash/Sh
- Test validation de snapshot (sourcing test)
- Test nettoyage automatique (7 jours retention)
- Test variables exclues (PWD, OLDPWD)
- Test timeout (10 secondes)

---

## 17. Résumé des Recommandations

### Actions Immédiates (Court terme - 1-2 semaines)

1. **Créer `cortex-collab/`:**
   - Implémenter `CollabHandler` avec les 4 outils (spawn_agent, send_input, wait, close_agent)
   - Implémenter `AgentControl` dans `cortex-agents/`
   - Ajouter `AgentStatus` enum avec is_final()
   - Implémenter `Guards` avec SpawnReservation RAII

2. **Améliorer Feature Flags:**
   - Ajouter `Stage` enum (UnderDevelopment, Experimental, Stable, Deprecated, Removed)
   - Implémenter `/experimental` menu dans TUI
   - Ajouter métriques OTel pour features toggles

### Actions Moyen Terme (1-2 mois)

3. **Créer `cortex-network-proxy/`:**
   - Protection SSRF complète (tous RFC)
   - DomainPattern avec wildcards (`*`, `**`)
   - NetworkMode (Full, Limited, Disabled)
   - GlobSet pour matching performant
   - Hot-reload de config

4. **Créer `cortex-shell-snapshot/`:**
   - Scripts de capture pour Zsh/Bash/Sh
   - Validation de snapshot
   - Nettoyage automatique
   - Intégration avec session

5. **Améliorer `cortex-tui/`:**
   - Backtracking system avec overlay
   - Collaboration modes switcher
   - Steer mode (Enter submit immédiat)

### Actions Long Terme (3+ mois)

6. **Créer `cortex-execpolicy/`:**
   - Policy engine avec rules
   - Decision types (Allow/Prompt/Forbidden)
   - Pattern matching avec alternatives

7. **IDE Integration:**
   - App-server JSON-RPC pour VS Code
   - Protocol pour communication IDE

8. **WebSocket Transport:**
   - Alternative au SSE streaming
   - Responses API proxy

---

## Références

- **Repository Codex:** https://github.com/openai/codex
- **Documentation Codex:** https://developers.openai.com/codex
- **Discussion Native CLI:** https://github.com/openai/codex/discussions/1174

---

*Document généré à partir de l'analyse directe du code source OpenAI Codex*  
*Repository: https://github.com/openai/codex*  
*Clone et analyse effectués le 2026-01-27*
