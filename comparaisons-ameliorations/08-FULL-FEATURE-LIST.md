# LISTE COMPLETE DES AMELIORATIONS A IMPLEMENTER

## Legende
- 🔴 **CRITIQUE** - Securite ou fonctionnalite majeure manquante
- 🟠 **HAUTE** - Important pour parite avec Codex
- 🟡 **MOYENNE** - Amelioration significative
- 🟢 **BASSE** - Nice to have

---

## 1. SANDBOXING (🔴 CRITIQUE)

### Windows
| # | Feature | Fichier Source Codex | Effort |
|---|---------|---------------------|--------|
| 1.1 | ACL-based file restriction | `windows-sandbox-rs/src/acl.rs` | Eleve |
| 1.2 | Network blocking via env vars | `windows-sandbox-rs/src/env.rs` | Moyen |
| 1.3 | World-writable audit | `windows-sandbox-rs/src/audit.rs` | Moyen |
| 1.4 | Capability SIDs | `windows-sandbox-rs/src/cap.rs` | Moyen |
| 1.5 | CreateProcessAsUserW workflow | `windows-sandbox-rs/src/lib.rs` | Eleve |
| 1.6 | NUL device ACL | `windows-sandbox-rs/src/allow.rs` | Faible |

### macOS
| # | Feature | Description | Effort |
|---|---------|-------------|--------|
| 1.7 | .git/.cortex read-only | Protection via `require-not` | Faible |
| 1.8 | Path canonicalization | /var vs /private/var | Faible |
| 1.9 | Git worktree detection | Parse `.git` file | Faible |

---

## 2. TUI (🟠 HAUTE)

| # | Feature | Description | Effort |
|---|---------|-------------|--------|
| 2.1 | 🔴 Skill mentions ($skill_name) | Parse et injection skills | Moyen |
| 2.2 | 🔴 File search (@filename) | Popup recherche fichiers | Moyen |
| 2.3 | 🟠 Backtrack system (Esc-Esc-Enter) | Undo conversation turns | Moyen |
| 2.4 | 🟠 Streaming markdown | Rendu markdown en streaming | Moyen |
| 2.5 | 🟡 Skill popup | Selection visuelle skills | Faible |
| 2.6 | 🟡 Thread rollback | UI pour rollback N turns | Faible |

---

## 3. CORE ENGINE (🟠 HAUTE)

| # | Feature | Fichier Source Codex | Effort |
|---|---------|---------------------|--------|
| 3.1 | 🟠 ExecPolicy rules system | `exec_policy.rs` | Eleve |
| 3.2 | 🟠 ThreadManager | `thread_manager.rs` | Moyen |
| 3.3 | 🟠 Unified Exec (ConPTY) | `unified_exec/` | Eleve |
| 3.4 | 🟡 Remote compaction | `compact_remote.rs` | Moyen |
| 3.5 | 🟡 Collaboration modes | `collab.rs` | Moyen |
| 3.6 | 🟡 Request user input tool | `handlers/request_user_input.rs` | Faible |
| 3.7 | 🟡 Turn diff tracker | `turn_diff_tracker.rs` | Moyen |
| 3.8 | 🟡 Shell snapshot | `shell_snapshot.rs` | Moyen |
| 3.9 | 🟢 Environment context | `environment_context.rs` | Faible |
| 3.10 | 🟢 Connectors | `connectors.rs` | Faible |

---

## 4. MCP (🟠 HAUTE)

| # | Feature | Description | Effort |
|---|---------|-------------|--------|
| 4.1 | 🔴 OAuth 2.0 pour MCP servers | Token storage + refresh | Moyen |
| 4.2 | 🟠 Outils "cortex" / "cortex-reply" | Exposer Cortex comme tool MCP | Faible |
| 4.3 | 🟠 Elicitation (approbations) | Interactive approvals | Moyen |
| 4.4 | 🟡 Protocol 2025-06-18 | Mise a jour schema | Faible |
| 4.5 | 🟢 ToolAnnotations | readOnlyHint, destructiveHint | Faible |
| 4.6 | 🟢 AudioContent | Support audio | Faible |

---

## 5. SKILLS / AGENTS.MD (🟠 HAUTE)

| # | Feature | Description | Effort |
|---|---------|-------------|--------|
| 5.1 | 🔴 $skill mentions | Detection et injection | Moyen |
| 5.2 | 🔴 AGENTS.md hierarchique | Instructions projet | Faible |
| 5.3 | 🟡 Format SKILL.md | YAML frontmatter + markdown | Faible |
| 5.4 | 🟡 Skill scopes hierarchy | Repo/User/System/Admin | Moyen |
| 5.5 | 🟢 Progressive disclosure | Chargement progressif | Moyen |
| 5.6 | 🟢 Skill creator/installer | Built-in skills | Faible |

---

## 6. AUTHENTIFICATION (🟠 HAUTE)

| # | Feature | Description | Effort |
|---|---------|-------------|--------|
| 6.1 | 🔴 Token auto-refresh | Refresh avant expiration | Moyen |
| 6.2 | 🟠 AuthManager centralise | Cache thread-safe | Moyen |
| 6.3 | 🟡 Auto storage mode | Keyring -> file fallback | Faible |
| 6.4 | 🟡 ChatGPT token exchange | ID token -> API key | Faible |
| 6.5 | 🟡 UnauthorizedRecovery | State machine 401 | Faible |

---

## 7. SDK (🟡 MOYENNE)

| # | Feature | Description | Effort |
|---|---------|-------------|--------|
| 7.1 | 🟠 SDK TypeScript | Classes Cortex, Thread, Turn | Eleve |
| 7.2 | 🟡 AsyncGenerator streaming | Streaming events types | Moyen |
| 7.3 | 🟡 Structured output | JSON Schema support | Moyen |
| 7.4 | 🟢 SDK Python | Automation/scripting | Eleve |
| 7.5 | 🟢 Distribution NPM | @cortexlm/cortex | Moyen |

---

## 8. APP SERVER (🟡 MOYENNE)

| # | Feature | Description | Effort |
|---|---------|-------------|--------|
| 8.1 | 🟡 JSON-RPC 2.0 protocol | Pour IDE integration | Eleve |
| 8.2 | 🟡 Thread/Turn lifecycle | Start/interrupt/rollback | Moyen |
| 8.3 | 🟡 Bidirectional approvals | Request/response flow | Moyen |
| 8.4 | 🟢 Initialize handshake | Protocol validation | Faible |
| 8.5 | 🟢 Rate limits endpoint | account/rateLimits/read | Faible |

---

## 9. EXEC SYSTEM (🟡 MOYENNE)

| # | Feature | Description | Effort |
|---|---------|-------------|--------|
| 9.1 | 🟠 exec-server MCP | Interception execve | Eleve |
| 9.2 | 🟠 Protocole d'escalade | Socket Unix communication | Eleve |
| 9.3 | 🟡 Module PTY complet | POSIX + ConPTY | Moyen |
| 9.4 | 🟡 Politique declarative | Rules TOML/Starlark | Moyen |
| 9.5 | 🟢 Approval modes etendus | untrusted, on-failure, on-request | Faible |

---

## 10. CLI (🟢 BASSE)

| # | Feature | Description | Effort |
|---|---------|-------------|--------|
| 10.1 | 🟢 `fork` command | Fork session | Faible |
| 10.2 | 🟢 `apply` command | Apply git patches | Faible |
| 10.3 | 🟢 `review` command | Code review mode | Faible |
| 10.4 | 🟢 `cloud` command | Cloud tasks integration | Moyen |

---

## RESUME PAR PRIORITE

| Priorite | Count | Effort Total |
|----------|-------|--------------|
| 🔴 CRITIQUE | 8 | ~6-8 semaines |
| 🟠 HAUTE | 18 | ~8-12 semaines |
| 🟡 MOYENNE | 20 | ~6-8 semaines |
| 🟢 BASSE | 12 | ~4-6 semaines |
| **TOTAL** | **58** | **~24-34 semaines** |

---

## ROADMAP SUGGEREE

### Sprint 1-2: Securite Critique
- 1.1-1.5 Windows Sandbox
- 6.1 Token auto-refresh

### Sprint 3-4: UX Core
- 2.1 Skill mentions
- 2.2 File search
- 5.1-5.2 AGENTS.md

### Sprint 5-6: TUI Polish
- 2.3 Backtrack
- 2.4 Streaming markdown

### Sprint 7-8: MCP Complet
- 4.1 OAuth MCP
- 4.2-4.3 Tools + Elicitation

### Sprint 9-10: SDK
- 7.1-7.3 TypeScript SDK

### Sprint 11-12: Polish
- Items restants selon priorite
