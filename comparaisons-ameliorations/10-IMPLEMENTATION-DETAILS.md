# DETAILS D'IMPLEMENTATION PAR CATEGORIE
## Reference Technique pour les Agents

**Date**: 2026-01-26

---

## 1. WINDOWS SANDBOX (12-17 jours)

### Architecture Finale
```
src-tauri/src/sandbox/
├── mod.rs           # Exports et orchestration
├── acl.rs           # ACL manipulation (624 lignes)
├── audit.rs         # World-writable scan (299 lignes)
├── cap.rs           # Capability SID (67 lignes)
├── dpapi.rs         # DPAPI encryption (75 lignes)
├── env.rs           # Network blocking (147 lignes)
├── identity.rs      # Sandbox credentials (175 lignes)
├── process.rs       # CreateProcessAsUserW (136 lignes)
├── sandbox_users.rs # User provisioning (343 lignes)
├── token.rs         # Restricted tokens (365 lignes)
└── winutil.rs       # Windows utilities (103 lignes)
```

### Dependencies Cargo
```toml
[target.'cfg(windows)'.dependencies.windows-sys]
version = "0.52"
features = [
    "Win32_Foundation",
    "Win32_Security",
    "Win32_Security_Authorization",
    "Win32_Security_Cryptography",
    "Win32_Storage_FileSystem",
    "Win32_System_Threading",
    "Win32_System_Pipes",
    "Win32_NetworkManagement_NetManagement",
]
```

### APIs Windows Cles
- `CreateRestrictedToken` - Tokens avec privileges reduits
- `SetNamedSecurityInfoW` - Modification ACL
- `CreateProcessAsUserW` - Execution sous utilisateur sandbox
- `NetUserAdd` - Creation utilisateurs locaux
- `CryptProtectData` - DPAPI pour mots de passe

### Ordre Implementation
1. winutil.rs (0.5j) - Prerequis
2. acl.rs (2-3j) - Coeur systeme
3. cap.rs + token.rs (2j)
4. dpapi.rs + sandbox_users.rs + identity.rs (2-3j)
5. env.rs + process.rs + audit.rs (2.5j)
6. Integration ACP (1-2j)

---

## 2. TUI FEATURES (16-20 jours)

### Architecture Finale
```
cortex-tui/src/
├── skills/
│   ├── helpers.rs      # Fuzzy match, display names
│   └── mod.rs          # find_skill_mentions()
├── search/
│   ├── file_search.rs  # FileSearchManager
│   └── mod.rs
├── backtrack/
│   └── mod.rs          # BacktrackState machine
├── render/
│   └── markdown.rs     # MarkdownStreamCollector
└── widgets/
    ├── autocomplete.rs # Extend: Skill + File triggers
    └── transcript_overlay.rs # Backtrack overlay
```

### Skill Popup ($skill)
```rust
pub enum AutocompleteTrigger {
    Slash,      // Existant: /commands
    Skill,      // NOUVEAU: $skill_name
    File,       // NOUVEAU: @filename
}

pub fn find_skill_mentions(text: &str, skills: &[Skill]) -> Vec<Skill> {
    let mut seen = HashSet::new();
    skills.iter()
        .filter(|skill| {
            let needle = format!("${}", skill.metadata.name);
            text.contains(&needle) && seen.insert(skill.metadata.name.clone())
        })
        .cloned()
        .collect()
}
```

### File Search (@filename)
```rust
pub struct FileSearchManager {
    debounce: Duration,  // 100ms
    tx: mpsc::Sender<String>,
    cancel_token: CancellationToken,
}

impl FileSearchManager {
    pub async fn search(&self, query: String) -> Vec<PathBuf>;
    pub fn cancel_pending(&self);
}
```

### Backtrack State Machine
```
Idle → [Esc] → Primed → [Esc] → Overlay Open
         │                    ↓
         │              [Esc/Left] → Step back
         │              [Right] → Step forward
         │              [Enter] → Confirm rollback
         │              [q] → Close
         └── [Other] → Reset
```

### Streaming Markdown
```rust
pub struct MarkdownStreamCollector {
    buffer: String,
    committed_line_count: usize,
    width: Option<usize>,
}

impl MarkdownStreamCollector {
    pub fn push_delta(&mut self, delta: &str);
    pub fn commit_complete_lines(&mut self) -> Vec<Line<'static>>;
    pub fn finalize_and_drain(&mut self) -> Vec<Line<'static>>;
}
```

---

## 3. SKILLS & AGENTS.MD (10 jours)

### Architecture Finale
```
cortex-engine/src/
├── skills/
│   ├── mod.rs          # SkillMetadata, SkillScope
│   ├── loader.rs       # Discovery & YAML parsing
│   ├── model.rs        # SkillLoadOutcome, SkillInterface
│   ├── manager.rs      # SkillsManager avec caching
│   ├── render.rs       # System prompt rendering
│   ├── injection.rs    # On-demand content
│   └── system.rs       # Embedded system skills
├── instructions/
│   └── user_instructions.rs  # AGENTS.md formatting
└── project_doc.rs      # Hierarchical discovery
```

### SkillScope Hierarchy
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillScope {
    Repo,    // .cortex/skills/ (highest)
    User,    // ~/.cortex/skills/
    System,  // Bundled
    Admin,   // /etc/cortex/skills/
}
```

### AGENTS.md Discovery
```rust
pub async fn read_project_docs(config: &Config) -> io::Result<Option<String>> {
    // 1. Find git root
    // 2. Walk git root → cwd, collect AGENTS.md
    // 3. Concatenate (root first, cwd last)
    // 4. Respect max_bytes
}

pub const DEFAULT_PROJECT_DOC_FILENAME: &str = "AGENTS.md";
pub const LOCAL_PROJECT_DOC_FILENAME: &str = "AGENTS.override.md";
```

### Progressive Disclosure
- System prompt: Metadata seulement (nom, description, chemin)
- On-demand: Contenu complet quand $skill mentionne
- Cache par cwd avec invalidation

---

## 4. MCP OAUTH (18 jours)

### Architecture Finale
```
cortex-mcp-client/src/
├── oauth.rs              # StoredOAuthTokens, OAuthPersistor
├── perform_oauth_login.rs # Flow OAuth, callback server
├── auth_status.rs        # Detection capabilities
└── elicitation.rs        # SendElicitation type

cortex-mcp-types/src/
├── lib.rs                # PROTOCOL_VERSION = "2025-06-18"
├── elicitation.rs        # ElicitationRequestParams, ElicitationResult
└── audio.rs              # AudioContent (nouveau)
```

### OAuth Flow
```rust
pub struct OAuthPersistor {
    server_name: String,
    url: String,
    authorization_manager: Arc<Mutex<AuthorizationManager>>,
    store_mode: OAuthCredentialsStoreMode,
    last_credentials: Mutex<Option<StoredOAuthTokens>>,
}

pub enum OAuthCredentialsStoreMode {
    Auto,    // Keyring → file fallback
    File,    // CORTEX_HOME/.credentials.json
    Keyring, // Keyring uniquement
}
```

### Elicitation Types
```rust
pub struct ElicitationRequestParams {
    pub message: String,
    pub requested_schema: Option<Value>,
}

pub struct ElicitationResult {
    pub action: ElicitationAction,
    pub content: Option<Value>,
}

pub enum ElicitationAction {
    Accept,
    Decline,
    Cancel,
}
```

### Dependencies
```toml
oauth2 = "5"
rmcp = { version = "x.x", features = ["auth", "client"] }
sha2 = "0.10"
tiny_http = "0.12"
webbrowser = "1.0"
```

---

## 5. AUTH TOKEN REFRESH (10-13 jours)

### Architecture Finale
```
cortex-login/src/
├── token_refresh.rs    # try_refresh_token(), should_refresh()
└── error.rs            # AuthErrorKind (Expired, Exhausted, Revoked)

cortex-engine/src/
└── auth_manager.rs     # AuthManager singleton
```

### AuthManager
```rust
pub struct AuthManager {
    cache: RwLock<CachedAuth>,
    keyring: Arc<dyn KeyringStore>,
    refresh_threshold: Duration,  // 5 minutes before expiry
}

impl AuthManager {
    pub async fn auth(&self) -> Result<AuthToken, AuthError>;
    pub fn auth_cached(&self) -> Option<AuthToken>;
    pub async fn reload(&self) -> Result<(), AuthError>;
    pub async fn logout(&self) -> Result<(), AuthError>;
}
```

### Token Refresh Logic
```rust
pub fn should_refresh(token: &AuthToken) -> bool {
    let now = SystemTime::now();
    let threshold = Duration::from_secs(300); // 5 min
    token.expires_at.saturating_sub(threshold) < now
}

pub enum AuthErrorKind {
    Expired,     // Token expire, refresh possible
    Exhausted,   // Refresh token expire
    Revoked,     // Token revoque serveur
    Network,     // Erreur reseau
}
```

---

## 6. CORE ENGINE (20-25 jours)

### Architecture Finale
```
cortex-engine/src/
├── exec_policy.rs           # Policy manager integration
├── turn_diff_tracker.rs     # Port Codex (31KB)
├── thread_manager/
│   ├── mod.rs               # ThreadManager
│   ├── thread.rs            # CortexThread wrapper
│   └── state.rs             # Shared state
├── unified_exec/
│   ├── mod.rs               # Interface principale
│   ├── process.rs           # UnifiedExecProcess
│   ├── process_manager.rs   # ProcessManager
│   ├── async_watcher.rs     # Output streaming
│   └── head_tail_buffer.rs  # Buffer circulaire
└── collaboration/
    ├── mod.rs
    ├── modes.rs             # Presets
    └── templates/
        ├── plan.md
        ├── code.md
        └── pair_programming.md
```

### ExecPolicy Rules (Starlark)
```starlark
prefix_rule(
    pattern = ["git", ["commit", "push"]],
    decision = "prompt",
    justification = "Git operations modify repository",
    match = [["git", "commit"]],
    not_match = [["git", "status"]]
)
```

### ThreadManager
```rust
pub struct ThreadManager {
    threads: Arc<RwLock<HashMap<ThreadId, CortexThread>>>,
    broadcast_tx: broadcast::Sender<ThreadEvent>,
    config: Arc<ArcSwap<Config>>,
}

impl ThreadManager {
    pub async fn create_thread(&self) -> Result<ThreadId>;
    pub async fn fork_thread(&self, id: ThreadId) -> Result<ThreadId>;
    pub fn subscribe(&self) -> broadcast::Receiver<ThreadEvent>;
}
```

### Dependencies
```toml
starlark = "0.12"
multimap = "0.9"
arc-swap = "1.6"
portable-pty = "0.8"
```

---

## 7. EXEC-SERVER MCP (26-32 jours)

### Architecture Finale
```
cortex-exec-server/         # Nouveau crate
├── src/
│   ├── main.rs             # cortex-exec-mcp-server binary
│   ├── wrapper.rs          # cortex-execve-wrapper binary
│   ├── posix.rs            # MCP server logic
│   └── escalate/
│       ├── mod.rs
│       ├── protocol.rs     # EscalateRequest/Response
│       ├── server.rs       # Socket server
│       └── client.rs       # Wrapper client

cortex-escalate-protocol/   # Nouveau crate
├── src/
│   ├── lib.rs
│   ├── message.rs          # Protocol types
│   └── socket.rs           # Unix socket helpers

cortex-pty/                 # Nouveau crate
├── src/
│   ├── lib.rs
│   ├── pty.rs              # POSIX PTY
│   ├── conpty.rs           # Windows ConPTY
│   └── process.rs          # ProcessHandle
```

### Escalation Protocol
```rust
pub struct EscalateRequest {
    pub file: PathBuf,
    pub argv: Vec<String>,
    pub workdir: PathBuf,
    pub env: HashMap<String, String>,
}

pub enum EscalateAction {
    Run,        // Execute dans sandbox
    Escalate,   // Execute hors sandbox
    Deny,       // Rejeter
}
```

---

## 8. MACOS SEATBELT (5-7 jours)

### Modifications seatbelt.rs
```rust
// 1. Read-only protection avec require-not
pub struct WritableRoot {
    pub root: PathBuf,
    pub read_only_subpaths: Vec<PathBuf>,
}

// Genere:
// (allow file-write*
//   (require-all 
//     (subpath (param "WRITABLE_ROOT_0"))
//     (require-not (subpath (param "WRITABLE_ROOT_0_RO_0")))
//   ))

// 2. Path canonicalization
fn canonicalize_path(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

// 3. Git worktree detection
fn resolve_gitdir_from_file(dot_git: &Path) -> Option<PathBuf> {
    let contents = std::fs::read_to_string(dot_git).ok()?;
    let (_, gitdir_raw) = contents.trim().split_once(':')?;
    // ... resolve path
}

// 4. DARWIN_USER_CACHE_DIR
fn get_darwin_user_cache_dir() -> Option<PathBuf> {
    let s = confstr(libc::_CS_DARWIN_USER_CACHE_DIR)?;
    PathBuf::from(s).canonicalize().ok()
}
```

---

## CHECKLIST VALIDATION PAR PHASE

### Phase 1: Fondations
- [ ] Protocol 2025-06-18 compile
- [ ] Tests unitaires skills base
- [ ] Turn diff tracker fonctionnel
- [ ] Windows utils build

### Phase 2: Windows Sandbox
- [ ] ACL tests (create, modify, verify)
- [ ] Token restriction functional
- [ ] User creation works (admin)
- [ ] Process spawn in sandbox

### Phase 3: Auth & MCP
- [ ] OAuth flow E2E test
- [ ] Token refresh automatic
- [ ] Elicitation UI functional

### Phase 4: Skills
- [ ] $skill detection works
- [ ] AGENTS.md discovered
- [ ] Skills cached properly

### Phase 5: TUI
- [ ] Skill popup shows on $
- [ ] File search debounces
- [ ] Markdown renders streaming
- [ ] Backtrack undoes turns

### Phase 6: Execution
- [ ] PTY spawn on all platforms
- [ ] Starlark rules load
- [ ] ThreadManager multi-thread
- [ ] Windows process sandboxed

---

*Reference technique pour implementation multi-agents*
