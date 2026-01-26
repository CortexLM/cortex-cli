# SYNTHESE EXECUTIVE: Codex vs Cortex CLI

## Verdict Global

| Aspect | Codex | Cortex | Verdict |
|--------|-------|--------|---------|
| **Core Engine** | Focused, API-centric | Feature-rich, extensible | Cortex +features, Codex +polish |
| **TUI** | Markdown streaming, backtrack | 120 FPS, multi-provider | Different strengths |
| **Sandboxing** | Windows complet | Linux/macOS OK, Windows incomplet | **Codex gagne** |
| **MCP** | OAuth, protocol 2025-06-18 | Basique, protocol 2024-11-05 | **Codex gagne** |
| **Skills/Plugins** | SKILL.md, $mentions, AGENTS.md | Plugins dynamiques, hooks | Different paradigms |
| **SDK** | TypeScript complet | Editeurs (nvim, zed, jetbrains) | Different focus |
| **Distribution** | NPM avec binaires | Direct binary, self-update | Codex +accessible |
| **GUI Desktop** | Absent | Tauri + SolidJS | **Cortex gagne** |

---

## TOP 10 FONCTIONNALITES MANQUANTES (Priorite Critique)

| # | Fonctionnalite | Impact | Effort |
|---|---------------|--------|--------|
| 1 | **Windows Sandbox Complet** (ACL, env vars, audit) | Securite critique | Eleve |
| 2 | **Skill Mentions ($skill_name)** | UX majeure | Moyen |
| 3 | **AGENTS.md Hierarchique** | Personnalisation projet | Faible |
| 4 | **OAuth 2.0 pour MCP** | Integration MCP servers | Moyen |
| 5 | **Backtrack System (Undo)** | UX conversation | Moyen |
| 6 | **Streaming Markdown** | UX visuelle | Moyen |
| 7 | **File Search (@filename)** | Productivite | Moyen |
| 8 | **Token Auto-Refresh** | Fiabilite | Faible |
| 9 | **SDK TypeScript** | Ecosystem JS/TS | Eleve |
| 10 | **exec-server MCP** | Interception syscall | Eleve |

---

## AVANTAGES UNIQUES DE CORTEX (A Conserver)

1. **GUI Desktop** - Application Tauri complete
2. **Multi-Agent System** - 5 agents built-in, Agent Factory
3. **Plugins Dynamiques** - Architecture extensible
4. **Hook System** - Interception d'evenements
5. **SDKs Editeurs** - Neovim, Zed, JetBrains
6. **mDNS Discovery** - Decouverte reseau
7. **REST API** - Accessible universellement
8. **Browser Automation** - Playwright integre
9. **Image Generation** - DALL-E integre
10. **Undo/Redo** - Historique complet

---

## ROADMAP RECOMMANDEE

### Phase 1: Securite (Semaines 1-4)
- [ ] Windows Sandbox complet (ACL, env vars)
- [ ] Token auto-refresh
- [ ] SSRF protection renforcee

### Phase 2: UX Core (Semaines 5-8)
- [ ] Skill mentions ($skill_name)
- [ ] AGENTS.md hierarchique
- [ ] Backtrack system (Esc-Esc-Enter)
- [ ] Streaming markdown

### Phase 3: Integrations (Semaines 9-12)
- [ ] OAuth 2.0 pour MCP
- [ ] Protocol MCP 2025-06-18
- [ ] File search (@filename)
- [ ] exec-server MCP

### Phase 4: Ecosystem (Semaines 13-16)
- [ ] SDK TypeScript
- [ ] Distribution NPM
- [ ] VS Code extension

---

## FICHIERS DE CE DOSSIER

1. `00-SYNTHESE-EXECUTIVE.md` - Ce fichier
2. `01-CORE-ENGINE-GAPS.md` - Fonctionnalites core manquantes
3. `02-TUI-GAPS.md` - Fonctionnalites TUI manquantes
4. `03-SANDBOX-GAPS.md` - Gaps sandboxing (CRITIQUE)
5. `04-MCP-GAPS.md` - Gaps MCP
6. `05-SKILLS-GAPS.md` - Skills vs Plugins
7. `06-SDK-GAPS.md` - SDKs manquants
8. `07-AUTH-GAPS.md` - Authentification
9. `08-FULL-FEATURE-LIST.md` - Liste complete des ameliorations
