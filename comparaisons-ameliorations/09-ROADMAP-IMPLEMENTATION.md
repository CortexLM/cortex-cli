# ROADMAP D'IMPLEMENTATION - CORTEX CLI
## Plan de Mise a Niveau vers Parite Codex (100% Rust)

**Date**: 2026-01-26  
**Effort Total**: 117-134 jours (~24-27 semaines sequentiel)  
**Effort Optimise**: 10-12 semaines avec parallelisation multi-agents

---

## RESUME EXECUTIF

Ce document presente le plan d'implementation pour ajouter 58 fonctionnalites manquantes a Cortex CLI, identifiees lors de l'analyse comparative avec Codex. Le plan est organise en **6 phases** permettant un travail parallele de **jusqu'a 8 agents simultanement**.

### Priorites Critiques (MUST HAVE)
1. **Windows Sandbox Complet** - Securite critique
2. **Skills & AGENTS.md** - Fonctionnalite utilisateur majeure
3. **OAuth MCP** - Integration ecosysteme
4. **Token Auto-Refresh** - Fiabilite

### Avantages Cortex a Preserver
- GUI Desktop (Tauri)
- Multi-agent system
- Plugins dynamiques + hooks
- SDKs editeurs (nvim, zed, jetbrains)
- REST API + mDNS
- Encryption AES-256-GCM, SecretString

---

## PHASE 1: FONDATIONS (Semaines 1-2)
### 8 Agents en Parallele

```
┌─────────────────────────────────────────────────────────────────┐
│ PHASE 1: FONDATIONS - 8 AGENTS PARALLELES                       │
├─────────────────┬─────────────────┬─────────────────────────────┤
│ Agent 1         │ Agent 2         │ Agent 3                     │
│ Protocol Update │ Path Canon.     │ Keyring Trait               │
│ (2.5j)          │ macOS (1j)      │ (1j)                        │
├─────────────────┼─────────────────┼─────────────────────────────┤
│ Agent 4         │ Agent 5         │ Agent 6                     │
│ SKILL.md Format │ Skill Scopes    │ Collaboration Modes         │
│ (1j)            │ (1.5j)          │ (2-3j)                      │
├─────────────────┼─────────────────┼─────────────────────────────┤
│ Agent 7         │ Agent 8         │                             │
│ Turn Diff       │ winutil.rs      │                             │
│ Tracker (3-4j)  │ + base (2j)     │                             │
└─────────────────┴─────────────────┴─────────────────────────────┘
```

#### Agent 1: Protocol Update (2.5 jours)
**Fichiers**: `cortex-mcp-types/src/lib.rs`
- [ ] `PROTOCOL_VERSION = "2025-06-18"`
- [ ] Ajouter `AudioContent` type
- [ ] Ajouter `structured_content` a `CallToolResult`
- [ ] Ajouter `elicitation` a `ClientCapabilities`

#### Agent 2: macOS Path Canonicalization (1 jour)
**Fichiers**: `cortex-sandbox/src/seatbelt.rs`
- [ ] `canonicalize_path()` pour /var vs /private/var
- [ ] DARWIN_USER_CACHE_DIR via `libc::confstr`

#### Agent 3: Keyring Trait Abstraction (1 jour)
**Fichiers**: `cortex-keyring-store/src/lib.rs`
- [ ] Trait `KeyringStore` pour mocking
- [ ] `MockKeyringStore` pour tests
- [ ] Fallback file storage mode

#### Agent 4: Enhanced SKILL.md Format (1 jour)
**Fichiers**: `cortex-engine/src/skills.rs`
- [ ] `SkillInterface` struct (display_name, icon, brand_color)
- [ ] `short_description` field
- [ ] SKILL.toml parsing optionnel

#### Agent 5: Skill Scopes Hierarchy (1.5 jours)
**Fichiers**: `cortex-engine/src/skills.rs`
- [ ] Rename `SkillSource` → `SkillScope`
- [ ] Ajouter `System`, `Admin` scopes
- [ ] `priority()` method pour ordering

#### Agent 6: Collaboration Modes (2-3 jours)
**Fichiers**: `cortex-engine/src/collaboration/`
- [ ] `CollaborationMode` struct
- [ ] Presets: Plan, Code, Pair Programming, Execute
- [ ] Templates `.md` pour instructions

#### Agent 7: Turn Diff Tracker (3-4 jours)
**Fichiers**: `cortex-engine/src/turn_diff_tracker.rs`
- [ ] Port de Codex `turn_diff_tracker.rs`
- [ ] Snapshot baseline
- [ ] Unified diff compatible Git

#### Agent 8: Windows Utils Base (2 jours)
**Fichiers**: `src-tauri/src/sandbox/winutil.rs`
- [ ] `to_wide()`, `quote_args()`
- [ ] Foundation pour ACL module

**Livrables Phase 1**:
- Protocol MCP 2025-06-18
- Skills foundation
- Diff tracking
- Windows sandbox base

---

## PHASE 2: SECURITE WINDOWS (Semaines 3-4)
### 4 Agents en Parallele

```
┌─────────────────────────────────────────────────────────────────┐
│ PHASE 2: SECURITE WINDOWS - 4 AGENTS PARALLELES                 │
├─────────────────┬─────────────────┬─────────────────────────────┤
│ Agent 1         │ Agent 2         │ Agent 3                     │
│ ACL Module      │ Token/Cap       │ User Management             │
│ (2-3j)          │ (2j)            │ (2-3j)                      │
├─────────────────┼─────────────────┼─────────────────────────────┤
│ Agent 4         │                 │                             │
│ Env + Audit     │                 │                             │
│ (1.5j)          │                 │                             │
└─────────────────┴─────────────────┴─────────────────────────────┘
```

#### Agent 1: ACL Module (2-3 jours)
**Fichiers**: `src-tauri/src/sandbox/acl.rs`
- [ ] DACL manipulation via Windows API
- [ ] `SetNamedSecurityInfoW`, `GetNamedSecurityInfoW`
- [ ] Generic mask mapping

#### Agent 2: Token & Capabilities (2 jours)
**Fichiers**: `src-tauri/src/sandbox/cap.rs`, `token.rs`
- [ ] `CreateRestrictedToken`
- [ ] Capability SID generation (S-1-5-21-xxx)
- [ ] `DISABLE_MAX_PRIVILEGE`, `LUA_TOKEN`

#### Agent 3: User Management (2-3 jours)
**Fichiers**: `src-tauri/src/sandbox/sandbox_users.rs`, `identity.rs`, `dpapi.rs`
- [ ] `NetUserAdd`, `NetLocalGroupAddMembers`
- [ ] DPAPI encryption pour passwords
- [ ] Sandbox user provisioning

#### Agent 4: Env Blocking + Audit (1.5 jours)
**Fichiers**: `src-tauri/src/sandbox/env.rs`, `audit.rs`
- [ ] HTTP_PROXY/HTTPS_PROXY blocking
- [ ] World-writable directory audit
- [ ] CARGO_NET_OFFLINE, NPM_CONFIG_OFFLINE

**Livrables Phase 2**:
- ACL-based file restriction
- Restricted tokens
- Sandbox users
- Network soft-blocking

---

## PHASE 3: AUTHENTIFICATION & MCP (Semaines 5-6)
### 5 Agents en Parallele

```
┌─────────────────────────────────────────────────────────────────┐
│ PHASE 3: AUTH & MCP - 5 AGENTS PARALLELES                       │
├─────────────────┬─────────────────┬─────────────────────────────┤
│ Agent 1         │ Agent 2         │ Agent 3                     │
│ OAuth Flow      │ Token Refresh   │ AuthManager                 │
│ (3.5j)          │ (2-3j)          │ (3-4j)                      │
├─────────────────┼─────────────────┼─────────────────────────────┤
│ Agent 4         │ Agent 5         │                             │
│ Elicitation     │ OAuth Storage   │                             │
│ (3.5j)          │ (2j)            │                             │
└─────────────────┴─────────────────┴─────────────────────────────┘
```

#### Agent 1: OAuth 2.0 Flow (3.5 jours)
**Fichiers**: `cortex-mcp-client/src/oauth.rs`, `perform_oauth_login.rs`
- [ ] Authorization code flow avec callback
- [ ] Token refresh automatique
- [ ] `OAuthPersistor` avec storage

#### Agent 2: Token Auto-Refresh (2-3 jours)
**Fichiers**: `cortex-login/src/token_refresh.rs`
- [ ] `try_refresh_token()`
- [ ] `should_refresh()` (pre-expiration)
- [ ] Error classification (Expired/Exhausted/Revoked)

#### Agent 3: AuthManager Centralise (3-4 jours)
**Fichiers**: `cortex-engine/src/auth_manager.rs`
- [ ] `RwLock<CachedAuth>` thread-safe
- [ ] `auth()`, `auth_cached()`, `reload()`, `logout()`
- [ ] Singleton pattern dans engine

#### Agent 4: MCP Elicitation (3.5 jours)
**Fichiers**: `cortex-mcp-types/src/elicitation.rs`, `cortex-mcp-client/src/elicitation.rs`
- [ ] `ElicitationRequestParams`, `ElicitationResult`
- [ ] `SendElicitation` callback type
- [ ] UI integration hook

#### Agent 5: OAuth Storage (2 jours)
**Fichiers**: `cortex-mcp-client/src/oauth.rs`
- [ ] `StoredOAuthTokens` struct
- [ ] Keyring + file fallback
- [ ] `compute_store_key()` avec SHA256

**Livrables Phase 3**:
- OAuth 2.0 complet pour MCP
- Token auto-refresh
- Centralized auth management
- Approval elicitation

---

## PHASE 4: SKILLS & AGENTS.MD (Semaines 7-8)
### 4 Agents en Parallele

```
┌─────────────────────────────────────────────────────────────────┐
│ PHASE 4: SKILLS SYSTEM - 4 AGENTS PARALLELES                    │
├─────────────────┬─────────────────┬─────────────────────────────┤
│ Agent 1         │ Agent 2         │ Agent 3                     │
│ $skill Mentions │ AGENTS.md       │ Progressive                 │
│ (1.5j)          │ Hierarchy (2j)  │ Disclosure (2j)             │
├─────────────────┼─────────────────┼─────────────────────────────┤
│ Agent 4         │                 │                             │
│ SkillsManager   │                 │                             │
│ (2j)            │                 │                             │
└─────────────────┴─────────────────┴─────────────────────────────┘
```

#### Agent 1: $skill Mentions Detection (1.5 jours)
**Fichiers**: `cortex-engine/src/skills.rs`, `src/input.rs`
- [ ] `find_skill_mentions()` regex scanner
- [ ] `SkillMentionDetected` event
- [ ] Input preprocessing hook

#### Agent 2: AGENTS.md Hierarchical (2 jours)
**Fichiers**: `cortex-engine/src/project_doc.rs`
- [ ] `discover_project_doc_paths()` (git root → cwd)
- [ ] `read_project_docs()` avec concatenation
- [ ] `project_doc_max_bytes` config

#### Agent 3: Progressive Disclosure (2 jours)
**Fichiers**: `cortex-engine/src/skills/render.rs`, `injection.rs`
- [ ] `render_skills_section()` (metadata only)
- [ ] `build_skill_injections()` (on-demand content)
- [ ] Lazy loading pattern

#### Agent 4: SkillsManager (2 jours)
**Fichiers**: `cortex-engine/src/skills/manager.rs`
- [ ] `SkillsManager` avec caching par cwd
- [ ] `skills_for_cwd()` async
- [ ] `clear_cache()` pour hot-reload

**Livrables Phase 4**:
- $skill mentions dans input
- AGENTS.md hierarchique
- Lazy skill loading
- Skills caching

---

## PHASE 5: TUI & INTERFACE (Semaines 9-10)
### 4 Agents en Parallele

```
┌─────────────────────────────────────────────────────────────────┐
│ PHASE 5: TUI FEATURES - 4 AGENTS PARALLELES                     │
├─────────────────┬─────────────────┬─────────────────────────────┤
│ Agent 1         │ Agent 2         │ Agent 3                     │
│ Skill Popup     │ File Search     │ Streaming MD                │
│ (3-4j)          │ (4-5j)          │ (4-5j)                      │
├─────────────────┼─────────────────┼─────────────────────────────┤
│ Agent 4         │                 │                             │
│ Backtrack       │                 │                             │
│ System (5-6j)   │                 │                             │
└─────────────────┴─────────────────┴─────────────────────────────┘
```

#### Agent 1: Skill Popup (3-4 jours)
**Fichiers**: `cortex-tui/src/widgets/autocomplete.rs`
- [ ] `AutocompleteTrigger::Skill`
- [ ] Fuzzy matching skills
- [ ] $skill insertion

#### Agent 2: File Search (@filename) (4-5 jours)
**Fichiers**: `cortex-tui/src/search/file_search.rs`
- [ ] `FileSearchManager` avec debounce
- [ ] `AutocompleteTrigger::File`
- [ ] Glob/ripgrep integration

#### Agent 3: Streaming Markdown (4-5 jours)
**Fichiers**: `cortex-tui/src/render/markdown.rs`
- [ ] `MarkdownStreamCollector`
- [ ] Newline-gated rendering
- [ ] pulldown-cmark integration

#### Agent 4: Backtrack System (5-6 jours)
**Fichiers**: `cortex-tui/src/backtrack/mod.rs`, `widgets/transcript_overlay.rs`
- [ ] `BacktrackState` state machine
- [ ] Esc-Esc-Enter gesture
- [ ] `Op::ThreadRollback` protocol

**Livrables Phase 5**:
- Skill mentions UI ($)
- File search UI (@)
- Streaming markdown render
- Conversation backtrack

---

## PHASE 6: EXECUTION AVANCEE (Semaines 11-12)
### 5 Agents en Parallele

```
┌─────────────────────────────────────────────────────────────────┐
│ PHASE 6: EXEC SYSTEM - 5 AGENTS PARALLELES                      │
├─────────────────┬─────────────────┬─────────────────────────────┤
│ Agent 1         │ Agent 2         │ Agent 3                     │
│ PTY Module      │ ExecPolicy      │ ThreadManager               │
│ (4-5j)          │ Rules (5-6j)    │ (5-6j)                      │
├─────────────────┼─────────────────┼─────────────────────────────┤
│ Agent 4         │ Agent 5         │                             │
│ Process Exec    │ Unified Exec    │                             │
│ Windows (3-4j)  │ (6-7j)          │                             │
└─────────────────┴─────────────────┴─────────────────────────────┘
```

#### Agent 1: PTY Module (4-5 jours)
**Fichiers**: `cortex-pty/` (nouveau crate)
- [ ] POSIX PTY spawn
- [ ] Windows ConPTY support
- [ ] `ProcessHandle` unified interface

#### Agent 2: ExecPolicy Rules System (5-6 jours)
**Fichiers**: `cortex-execpolicy/src/rules_parser.rs`, `policy_manager.rs`
- [ ] Starlark parser pour `.rules`
- [ ] Pattern matching avec alternatives
- [ ] `Decision::Prompt` ajout

#### Agent 3: ThreadManager (5-6 jours)
**Fichiers**: `cortex-engine/src/thread_manager/`
- [ ] Multi-thread conversations
- [ ] Broadcasting via `tokio::sync::broadcast`
- [ ] Fork/Resume support

#### Agent 4: Process Execution Windows (3-4 jours)
**Fichiers**: `src-tauri/src/sandbox/process.rs`, `elevated_impl.rs`
- [ ] `CreateProcessAsUserW` workflow
- [ ] Named pipes pour I/O
- [ ] Sandbox integration

#### Agent 5: Unified Exec Enhancement (6-7 jours)
**Fichiers**: `cortex-engine/src/unified_exec/`
- [ ] `ProcessManager` avec store
- [ ] `async_watcher.rs` pour output streaming
- [ ] `head_tail_buffer.rs` circulaire

**Livrables Phase 6**:
- PTY cross-platform
- Declarative exec policies
- Multi-thread support
- Windows sandboxed execution

---

## PHASE OPTIONNELLE: EXEC-SERVER MCP
### Si ressources disponibles (4+ semaines supplementaires)

- exec-server MCP (interception execve)
- Escalation protocol (Unix socket)
- MCP tools cortex/cortex-reply
- Extended approval modes

---

## TABLEAU RECAPITULATIF PAR PHASE

| Phase | Semaines | Agents | Focus | Livrables Cles |
|-------|----------|--------|-------|----------------|
| **1** | 1-2 | 8 | Fondations | Protocol, Skills base, Diff tracking |
| **2** | 3-4 | 4 | Windows Sandbox | ACL, Tokens, Users, Audit |
| **3** | 5-6 | 5 | Auth & MCP | OAuth, Token refresh, Elicitation |
| **4** | 7-8 | 4 | Skills | $mentions, AGENTS.md, Manager |
| **5** | 9-10 | 4 | TUI | Popups, Markdown, Backtrack |
| **6** | 11-12 | 5 | Execution | PTY, Rules, ThreadManager |

---

## DEPENDANCES CRITIQUES

```
Protocol Update ──────────────► OAuth MCP
                              └► Elicitation

Keyring Trait ────────────────► Token Refresh
                              └► OAuth Storage

Skills Foundation ────────────► $skill Mentions
                              └► Progressive Disclosure
                              └► Skill Popup TUI

PTY Module ───────────────────► Unified Exec
                              └► Process Windows

ACL Module ───────────────────► Process Windows
                              └► Audit
```

---

## RISQUES ET MITIGATIONS

| Risque | Impact | Mitigation |
|--------|--------|------------|
| Windows sandbox eleve requis | Bloquant | Setup binaire separe avec manifest admin |
| Patched Bash pour exec-server | Complexe | Defer a phase optionnelle |
| Starlark binary size (+2MB) | Modere | Feature flag optionnel |
| ConPTY Windows < 1809 | Incompatibilite | Detection + fallback pipes |
| Breaking changes Session | Migration | Facade pattern pour compatibilite |

---

## METRIQUES DE SUCCES

- [ ] Tests unitaires: >80% coverage nouveaux modules
- [ ] Tests integration: Sandbox Windows fonctionnel
- [ ] Performance: Pas de regression >5% temps reponse
- [ ] Securite: Audit sandbox passe
- [ ] UX: $skill et @file fonctionnels dans TUI

---

## PROCHAINES ETAPES

1. **Validation** de ce roadmap par l'equipe
2. **Setup** des 8 agents pour Phase 1
3. **Sprint planning** detaille par agent
4. **CI/CD** pour tests automatises par phase
5. **Documentation** technique progressive

---

*Document genere le 2026-01-26 par analyse multi-agents Cortex CLI*
