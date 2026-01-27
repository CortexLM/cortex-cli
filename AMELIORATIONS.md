# AMELIORATIONS - Fonctionnalités Concurrentes Manquantes dans Cortex-CLI

Ce document analyse les fonctionnalités des concurrents (Droid/Factory.ai, Claude Code, OpenCode, Codex) et compare avec ce qui est **déjà implémenté** ou **manquant** dans cortex-cli.

**Date de mise à jour:** 2026-01-27
**Sources analysées:**
- Droid (Factory.ai) - docs.factory.ai
- Claude Code (Anthropic) - docs.anthropic.com/claude-code
- OpenCode (open-source) - opencode.ai
- OpenAI Codex - Analyse du repo codex-rs

---

## Table des Matières

1. [Résumé Exécutif](#1-résumé-exécutif)
2. [Fonctionnalités Actuelles de Cortex-CLI](#2-fonctionnalités-actuelles-de-cortex-cli)
3. [Gaps Critiques Restants](#3-gaps-critiques-restants)
4. [Gaps Importants](#4-gaps-importants)
5. [Gaps Utiles (Nice-to-have)](#5-gaps-utiles-nice-to-have)
6. [Tableau Comparatif Complet](#6-tableau-comparatif-complet)
7. [Priorisation des Améliorations](#7-priorisation-des-améliorations)

---

## 1. Résumé Exécutif

### État Actuel de Cortex-CLI

Cortex-CLI a fait des progrès significatifs et implémente maintenant de nombreuses fonctionnalités clés:

| Fonctionnalité | État | Crate/Module |
|----------------|:----:|--------------|
| **Custom Slash Commands** | ✅ | `cortex-commands` |
| **Agents System** | ✅ | `cortex-agents` |
| **Routing/Dispatch Decisions** | ✅ | `cortex-agents/routing.rs` |
| **Spec/Plan Mode** | ✅ | `cortex-agents/spec/` |
| **Hooks System** | ✅ | `cortex-hooks` |
| **Prompt-Based Hooks** | ✅ | `cortex-hooks/prompt_hook.rs` |
| **Session Env Persistence** | ✅ | `cortex-hooks/session_env.rs` |
| **Formatters Integration** | ✅ | `cortex-hooks/formatter.rs` |
| **Network Proxy** | ✅ | `cortex-network-proxy` |
| **Share Sessions** | ✅ | `cortex-share` |
| **Code Review** | ✅ | `cortex-review` |
| **Context Compaction** | ✅ | `cortex-compact` |
| **Undo/Redo (Ghost Commits)** | ✅ | `cortex-ghost` |
| **TUI Backtracking** | ✅ | `cortex-tui/backtrack.rs` |
| **LSP Integration** | ✅ | `cortex-lsp` |
| **Shell Snapshot** | ✅ | `cortex-shell-snapshot` |
| **MCP Client** | ✅ | `cortex-mcp-client` |
| **Plugins** | ✅ | `cortex-plugins` |
| **Sandbox (Linux/Windows)** | ✅ | `cortex-sandbox`, `cortex-linux-sandbox`, `cortex-windows-sandbox` |
| **GUI (Tauri)** | ✅ | `cortex-gui` |
| **Local Models (Ollama/LMStudio)** | ✅ | `cortex-ollama`, `cortex-lmstudio` |
| **Exec Policy** | ✅ | `cortex-execpolicy` |
| **Rate Limits** | ✅ | `cortex-ratelimits` |
| **Question Tool** | ✅ | `cortex-tui/question.rs` |
| **Mentions/@ System** | ✅ | `cortex-tui/mentions.rs` |
| **Collaboration Modes** | ✅ | `cortex-tui/collaboration_modes.rs` |

### Fonctionnalités Critiques Restantes à Implémenter

| Fonctionnalité | Claude Code | Droid | OpenCode | Codex | Cortex-CLI |
|----------------|:-----------:|:-----:|:--------:|:-----:|:----------:|
| **Swarms/Multi-Agent Parallel** | ✅ | ✅ | ❌ | ✅ | ⚠️ Partiel |
| **Background Agents (Async)** | ✅ | ✅ | ❌ | ❌ | ❌ |
| **Task DAG System** | ✅ | ❌ | ❌ | ❌ | ❌ |
| **MicroVM Isolation** | ❌ | ❌ | ❌ | ✅ | ❌ |
| **Cloud Execution** | ❌ | ✅ | ❌ | ✅ | ❌ |
| **Linear/Jira Integration** | ❌ | ✅ | ❌ | ❌ | ❌ |
| **SDK TypeScript/Python** | ❌ | ❌ | ❌ | ✅ | ❌ |
| **Slack Integration Native** | ❌ | ✅ | ❌ | ✅ | ❌ |

---

## 2. Fonctionnalités Actuelles de Cortex-CLI

### 2.1 Système de Commandes

**Crate:** `cortex-commands`, `cortex-tui/commands/`

**Commandes TUI disponibles:**

| Catégorie | Commandes |
|-----------|-----------|
| **Général** | `/help`, `/quit`, `/version`, `/upgrade`, `/settings`, `/reload-config`, `/copy`, `/theme`, `/compact`, `/palette`, `/init`, `/commands`, `/agents` |
| **Auth** | `/login`, `/logout`, `/account` |
| **Billing** | `/billing`, `/usage`, `/refresh` |
| **Session** | `/session`, `/clear`, `/new`, `/resume`, `/sessions`, `/fork`, `/rename`, `/favorite`, `/unfavorite`, `/export`, `/timeline`, `/rewind`, `/undo`, `/redo`, `/delete`, `/share` |
| **Navigation** | `/diff`, `/transcript`, `/history`, `/scroll`, `/goto` |
| **Files** | `/add`, `/remove`, `/search`, `/ls`, `/mention`, `/images`, `/tree`, `/context` |
| **Model** | `/model`, `/models`, `/approval`, `/sandbox`, `/auto`, `/temperature`, `/tokens` |
| **MCP** | `/mcp`, `/mcp-tools`, `/mcp-auth`, `/mcp-reload`, `/mcp-logs` |
| **Debug** | `/debug`, `/status`, `/config`, `/logs`, `/dump`, `/metrics` |

### 2.2 Système d'Agents

**Crate:** `cortex-agents`

**Fonctionnalités:**
- `AgentInfo` - Configuration complète d'agents (nom, mode, prompt, permissions, tools, model, temperature)
- `AgentMode` - Modes d'agents: `Subagent`, `Background`, `Interactive`, `Batch`
- `DispatchMode` - Modes de dispatch: `Sequential`, `Parallel`, `Background`, `Swarm`
- `TaskInfo` - Information sur les tâches avec dépendances de fichiers
- `RoutingDecision` - Décisions de routage intelligentes avec détection de conflits
- Détection automatique des conflits de fichiers entre tâches
- Estimation de durée des tâches

**Spec Mode:**
- `OperationMode` - Plan vs Build mode
- `SpecPlan` - Plans structurés avant implémentation
- `ModeTransition` - Transitions entre modes

### 2.3 Système de Hooks

**Crate:** `cortex-hooks`

**Types de hooks supportés:**
- `PreToolUse` - Avant exécution d'outil (peut bloquer)
- `PostToolUse` - Après exécution d'outil
- `PostToolUseFailure` - Après échec d'outil
- `UserPromptSubmit` - Soumission de prompt utilisateur
- `Notification` - Notifications
- `Stop` - Fin de réponse
- `SubagentStop` - Fin de subagent
- `SubagentStart` - Début de subagent
- `PreCompact` - Avant compaction
- `Setup` - Avec `--init`, `--init-only`, `--maintenance`
- `SessionStart` - Début de session
- `SessionEnd` - Fin de session

**Fonctionnalités:**
- Hooks basés sur commandes shell
- **Prompt-Based Hooks** (décisions contextuelles via LLM)
- Session env file pour variables persistantes (`session_env.rs`)
- Intégration de formatters automatiques
- Patterns de matching
- Support async

### 2.4 Network Proxy

**Crate:** `cortex-network-proxy`

**Fonctionnalités:**
- `PolicyEngine` - Moteur de politiques de sécurité réseau
- `NetworkMode` - Modes: `Full`, `Limited`, `Disabled`
- Protection SSRF
- Validation IP (loopback, non-public)
- Patterns de domaines (wildcards)
- Métriques de requêtes

### 2.5 Partage de Sessions

**Crate:** `cortex-share`

**Fonctionnalités:**
- Génération de liens de partage
- Durées configurables (1h, 24h, 7d, etc.)
- Synchronisation de sessions

### 2.6 Code Review

**Crate:** `cortex-review`

**Fonctionnalités:**
- Prompts de review structurés
- Targets de review (PR, commit, fichiers)
- Intégration avec git

### 2.7 Compaction

**Crate:** `cortex-compact`

**Fonctionnalités:**
- Compactor de contexte
- Summarizer intelligent
- Configuration de seuils

### 2.8 Undo/Redo

**Crates:** `cortex-ghost`, `cortex-tui/backtrack.rs`

**Fonctionnalités:**
- Ghost commits pour historique des modifications
- Restauration de fichiers
- Backtracking dans le TUI
- Commandes `/undo`, `/redo`, `/rewind`

### 2.9 TUI Avancé

**Crate:** `cortex-tui`

**Fonctionnalités:**
- `question.rs` - Question tool pour clarifications
- `mentions.rs` - Système @ pour fichiers/symboles
- `collaboration_modes.rs` - Modes de collaboration
- `backtrack.rs` - Navigation dans l'historique
- `external_editor.rs` - Éditeur externe
- `selection.rs` - Sélection de texte
- Widgets personnalisés
- Cards pour affichage structuré
- Input avancé avec completion

### 2.10 Intégrations

| Intégration | Crate | État |
|-------------|-------|:----:|
| MCP Client | `cortex-mcp-client` | ✅ |
| MCP Server | `cortex-mcp-server` | ✅ |
| LSP | `cortex-lsp` | ✅ |
| Ollama | `cortex-ollama` | ✅ |
| LM Studio | `cortex-lmstudio` | ✅ |
| Plugins | `cortex-plugins` | ✅ |
| GitHub | `cortex-cli/github_cmd.rs` | ✅ |
| App Server | `cortex-app-server` | ✅ |
| OpenTelemetry | `cortex-otel` | ✅ |

---

## 3. Gaps Critiques Restants

### 3.1 Background Agents avec Async Messaging 🔴

**Description:** Les subagents qui s'exécutent en arrière-plan et peuvent notifier l'agent principal de manière asynchrone.

**Présent dans:** Claude Code (v2.0.64+), Droid

**Manque à Cortex:**
- Exécution véritablement parallèle d'agents en arrière-plan
- Communication async entre agents (notifications, status updates)
- UI pour `/tasks` montrant les agents en cours
- Coordination implicite entre agents parallèles

**Impact:** Très élevé - Permet le multitasking et les tâches longues sans bloquer

---

### 3.2 Task System avec DAG 🔴

**Description:** Système de gestion de tâches avec graphe de dépendances (DAG) et persistance.

**Présent dans:** Claude Code (v2.1.16+)

**Manque à Cortex:**
- Graphe orienté acyclique pour dépendances entre tâches
- Persistance des tâches sur le filesystem
- Exécution parallèle de tâches indépendantes
- Hydration pattern pour continuité entre sessions

**Impact:** Très élevé - Meilleure gestion de projets complexes multi-fichiers

---

### 3.3 MicroVM Isolation 🔴

**Description:** Isolation via microVMs pour l'exécution cloud sécurisée.

**Présent dans:** Codex

**Manque à Cortex:**
- Chaque session dans sa propre microVM
- Isolation complète du host
- Ressources dédiées
- Cleanup automatique après session

**Impact:** Élevé - Sécurité de niveau production pour exécution cloud

---

### 3.4 Cloud Execution 🔴

**Description:** Exécution de tâches dans le cloud avec environnements dédiés.

**Présent dans:** Codex (Codex Cloud), Droid (Factory Exec)

**Manque à Cortex:**
- `cloud exec --env ENV_ID "task"`
- Best-of-N runs (1-4 tentatives parallèles)
- Environnements configurables
- Application des changements en local

**Impact:** Élevé - Scalabilité et isolation pour tâches lourdes

---

### 3.5 Intégrations Projet Management 🔴

**Description:** Intégrations natives avec Linear, Jira, Notion, Slack.

**Présent dans:** Droid, Codex (Slack)

**Manque à Cortex:**
- Linear: Mention @Factory, assignation de tickets
- Jira: Lecture automatique depuis liens
- Notion: Lecture de pages
- Slack: Interaction dans les channels

**Impact:** Élevé - Enterprise adoption et workflows automatisés

---

### 3.6 SDK Programmatique 🔴

**Description:** SDK pour intégrer Cortex dans des applications custom.

**Présent dans:** Codex (TypeScript SDK)

**Manque à Cortex:**
```typescript
import { Cortex } from "@cortex/sdk";
const agent = new Cortex();
const thread = await agent.startThread();
const result = await thread.run("Explore this repo");
```

**Impact:** Élevé - Automation et intégrations programmatiques

---

## 4. Gaps Importants

### 4.1 Auto-Compaction Intelligent 🟠

**État:** ⚠️ Partiel

`cortex-compact` existe mais manque:
- Compaction automatique à 64-75% (au lieu de 90%+)
- "Completion buffer" pour le raisonnement

---

### 4.2 /init Auto-AGENTS.md 🟠

**État:** ⚠️ Partiel

`/init` existe mais manque:
- Analyse automatique du projet
- Génération intelligente de AGENTS.md
- Détection de patterns de code
- Découverte des commandes build/test

---

### 4.3 Multiple AGENTS.md Support 🟠

**État:** ❌ Manquant

**Manque:**
- Support hiérarchique: `~/.cortex/AGENTS.md`, `<project>/AGENTS.md`, `<project>/.cortex/AGENTS.md`
- Précédence des fichiers plus spécifiques

---

### 4.4 Import Claude Code Agents 🟠

**État:** ❌ Manquant

**Manque:**
- Scan des répertoires `.claude/agents/`
- Mapping automatique des métadonnées et outils
- Prévention des duplicatas

---

### 4.5 Batched Tool Permissions 🟠

**État:** ❌ Manquant

**Manque:**
- Un seul prompt de permission pour les tool calls parallèles
- Moins d'interruptions lors d'opérations parallèles

---

### 4.6 Live Task Progress 🟠

**État:** ❌ Manquant

**Manque:**
- Affichage en temps réel des tool calls en cours
- Résultats intermédiaires visibles
- TodoWrite updates live

---

### 4.7 Directory-Specific Sessions 🟠

**État:** ❌ Manquant

**Manque:**
- Sessions liées automatiquement au répertoire de travail
- `/sessions` filtre par répertoire courant
- Changement automatique de cwd lors du chargement

---

### 4.8 Skills System 🟠

**État:** ⚠️ Partiel (via plugins)

**Manque:**
- Skills avec contexte isolé et hot reloading
- Wildcard pattern matching pour configurations
- SKILL.toml metadata
- Skills auto-allowed sans permission

---

### 4.9 MCP Registry Browser 🟠

**État:** ❌ Manquant

**Manque:**
- Browser interactif pour 30+ serveurs MCP pré-configurés
- Installation en un clic depuis `/mcp` → "Add from Registry"

---

### 4.10 Dynamic Tools Injection 🟠

**État:** ❌ Manquant

**Manque:**
- Injection d'outils dynamiques au démarrage via API
- Route tool calls/responses end-to-end

---

## 5. Gaps Utiles (Nice-to-have)

### 5.1 UX Améliorations 🟡

| Feature | État | Description |
|---------|:----:|-------------|
| History-Based Autocomplete | ❌ | Tab pour autocomplétion en mode bash |
| /personality Command | ❌ | Configurer la personnalité de l'agent |
| /rename Auto-Generated | ❌ | Noms générés automatiquement basés sur contenu |
| /statusline PS1 Import | ❌ | Status line personnalisée |
| /wrapped Stats | ❌ | Statistiques year-in-review |
| /terminal-setup | ❌ | Configuration keybindings |
| Image Compression | ❌ | Compression automatique avant upload |
| Bash Mode Toggle (!) | ❌ | Mode bash rapide avec `!` |

### 5.2 Session Features 🟡

| Feature | État | Description |
|---------|:----:|-------------|
| Session Export/Import | ⚠️ | Export existe, import URL manque |
| Remote Session Browse | ❌ | Browse sessions distantes (OAuth) |
| Cloud Session Sync | ❌ | Sync entre devices |
| Ephemeral Threads | ❌ | Threads avec metadata provenance |
| Thread Filtering | ❌ | Filtrage et unarchive |

### 5.3 Model & Config 🟡

| Feature | État | Description |
|---------|:----:|-------------|
| Reasoning Effort per Agent | ❌ | `reasoningEffort: high/medium/low` |
| Tool Categories | ❌ | `read-only`, `edit`, `execute`, `web` |
| Fallback Model | ❌ | Modèle de secours automatique |
| Max Budget USD | ❌ | Limite de budget en dollars |
| Max Turns Limit | ❌ | Limiter le nombre de tours agentiques |
| Setting Sources Control | ❌ | `--setting-sources user,project` |
| JSON Schema Output | ❌ | Outputs JSON validés contre schema |

### 5.4 CLI Flags 🟡

| Flag | État | Description |
|------|:----:|-------------|
| `--add-dir` | ❌ | Exposer répertoires additionnels |
| `--disable-slash-commands` | ❌ | Désactiver skills/commands |
| `--fork-session` | ⚠️ | Flag pour fork lors de resume |
| `--no-session-persistence` | ❌ | Sessions éphémères |
| `--strict-mcp-config` | ❌ | Uniquement MCP du config spécifié |
| `--include-partial-messages` | ❌ | Streaming events partiels |

---

## 6. Tableau Comparatif Complet

### 6.1 Features CLI de Base

| Feature | Cortex-CLI | Claude Code | Droid | OpenCode | Codex |
|---------|:----------:|:-----------:|:-----:|:--------:|:-----:|
| Interactive TUI | ✅ | ✅ | ✅ | ✅ | ✅ |
| Non-interactive exec | ✅ | ✅ | ✅ | ✅ | ✅ |
| Session resume | ✅ | ✅ | ✅ | ✅ | ✅ |
| Model selection | ✅ | ✅ | ✅ | ✅ | ✅ |
| Sandbox modes | ✅ | ✅ | ❌ | ❌ | ✅ |
| MCP support | ✅ | ✅ | ✅ | ✅ | ✅ |
| Shell completions | ✅ | ✅ | ✅ | ✅ | ✅ |
| Web search | ✅ | ❌ | ✅ | ✅ | ✅ |
| Image input | ✅ | ✅ | ✅ | ✅ | ✅ |

### 6.2 Features Avancées

| Feature | Cortex-CLI | Claude Code | Droid | OpenCode | Codex |
|---------|:----------:|:-----------:|:-----:|:--------:|:-----:|
| Subagents system | ✅ | ✅ | ✅ | ❌ | ✅ |
| Background agents | ⚠️ | ✅ | ✅ | ❌ | ❌ |
| Custom slash commands | ✅ | ✅ | ✅ | ✅ | ✅ |
| Plan/Spec mode | ✅ | ✅ | ✅ | ✅ | ✅ |
| Undo/redo | ✅ | ✅ | ❌ | ✅ | ✅ |
| Session sharing | ✅ | ✅ | ❌ | ✅ | ✅ |
| Question tool | ✅ | ❌ | ❌ | ✅ | ❌ |
| LSP integration | ✅ | ❌ | ❌ | ✅ | ✅ |
| Network proxy | ✅ | ❌ | ❌ | ❌ | ✅ |
| Shell snapshot | ✅ | ❌ | ❌ | ❌ | ✅ |
| TUI backtracking | ✅ | ❌ | ❌ | ❌ | ✅ |

### 6.3 Hooks & Configuration

| Feature | Cortex-CLI | Claude Code | Droid | OpenCode | Codex |
|---------|:----------:|:-----------:|:-----:|:--------:|:-----:|
| Hook events system | ✅ | ✅ | ✅ | ❌ | ❌ |
| Prompt-based hooks | ✅ | ✅ | ❌ | ❌ | ❌ |
| Session env persistence | ✅ | ✅ | ❌ | ❌ | ✅ |
| System prompt override | ✅ | ✅ | ✅ | ✅ | ✅ |
| Per-tool permissions | ✅ | ✅ | ❌ | ✅ | ✅ |
| Formatter integration | ✅ | ✅ | ✅ | ❌ | ❌ |

### 6.4 Intégrations Externes

| Feature | Cortex-CLI | Claude Code | Droid | OpenCode | Codex |
|---------|:----------:|:-----------:|:-----:|:--------:|:-----:|
| VS Code | ⚠️ | ✅ | ✅ | ✅ | ✅ |
| JetBrains | ❌ | ✅ | ✅ | ❌ | ❌ |
| GitHub Actions | ✅ | ✅ | ✅ | ✅ | ❌ |
| Linear | ❌ | ❌ | ✅ | ❌ | ❌ |
| Jira | ❌ | ❌ | ✅ | ❌ | ❌ |
| Notion | ❌ | ❌ | ✅ | ❌ | ❌ |
| Slack | ❌ | ❌ | ✅ | ❌ | ✅ |

---

## 7. Priorisation des Améliorations

### 🔴 Priorité 1 - Critique (0-3 mois)

| Fonctionnalité | Effort | Impact | Notes |
|----------------|:------:|:------:|-------|
| Background Agents Async | Élevé | Très élevé | Multitasking essentiel |
| Task DAG System | Élevé | Très élevé | Projets complexes |
| SDK TypeScript | Moyen | Élevé | Automation/CI |
| Slack Integration | Moyen | Élevé | Enterprise adoption |

### 🟠 Priorité 2 - Important (3-6 mois)

| Fonctionnalité | Effort | Impact | Notes |
|----------------|:------:|:------:|-------|
| Linear/Jira Integration | Moyen | Moyen | Workflows enterprise |
| MCP Registry Browser | Moyen | Moyen | DX amélioration |
| Auto-Compaction Intelligent | Bas | Moyen | Performance |
| /init Auto-AGENTS.md | Moyen | Moyen | Onboarding |
| Multiple AGENTS.md | Bas | Moyen | Configuration flexible |
| Live Task Progress | Moyen | Moyen | UX improvement |
| Skills System Complet | Moyen | Moyen | Extensibilité |

### 🟡 Priorité 3 - Utile (6+ mois)

| Fonctionnalité | Effort | Impact | Notes |
|----------------|:------:|:------:|-------|
| Cloud Execution | Très élevé | Moyen | Infrastructure lourde |
| MicroVM Isolation | Très élevé | Moyen | Sécurité avancée |
| Import Claude Agents | Bas | Bas | Migration facile |
| Directory-Specific Sessions | Moyen | Bas | UX polish |
| VS Code Extension Complète | Élevé | Moyen | IDE integration |

---

## Légende

- ✅ = Implémenté complètement
- ⚠️ = Implémenté partiellement
- ❌ = Non implémenté

---

*Document mis à jour le 2026-01-27*
*Dernière vérification codebase: 2026-01-27*
*Sources: docs.anthropic.com, docs.factory.ai, opencode.ai, github.com/openai/codex*
