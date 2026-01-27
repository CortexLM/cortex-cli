# AMELIORATIONS - Fonctionnalités Concurrentes Manquantes dans Cortex-CLI

Ce document analyse les fonctionnalités des concurrents (Droid/Factory.ai, Claude Code, OpenCode, Codex) qui ne sont **pas présentes dans cortex-cli**, afin d'identifier les opportunités d'amélioration.

**Date de création:** 2026-01-27  
**Sources analysées:**
- Droid (Factory.ai) - docs.factory.ai
- Claude Code (Anthropic) - docs.anthropic.com/claude-code
- OpenCode (open-source) - opencode.ai
- OpenAI Codex - Analyse du repo codex-rs

---

## Table des Matières

1. [Résumé Exécutif](#1-résumé-exécutif)
2. [Claude Code - Fonctionnalités Manquantes](#2-claude-code---fonctionnalités-manquantes)
3. [Droid (Factory.ai) - Fonctionnalités Manquantes](#3-droid-factoryai---fonctionnalités-manquantes)
4. [OpenCode - Fonctionnalités Manquantes](#4-opencode---fonctionnalités-manquantes)
5. [OpenAI Codex - Fonctionnalités Manquantes](#5-openai-codex---fonctionnalités-manquantes)
6. [Priorisation des Améliorations](#6-priorisation-des-améliorations)
7. [Tableau Comparatif Complet](#7-tableau-comparatif-complet)
8. [Nouvelles Découvertes - Mise à jour 2026-01-27](#8-nouvelles-découvertes---mise-à-jour-2026-01-27)
9. [Tableau Comparatif Mis à Jour](#9-tableau-comparatif-mis-à-jour)
10. [Nouvelles Priorisations](#10-nouvelles-priorisations)
11. [Résumé des Gaps Critiques](#11-résumé-des-gaps-critiques)
...
41. [Fonctionnalités Actuelles de Cortex-CLI](#41-fonctionnalités-actuelles-de-cortex-cli-mise-à-jour-2026-01-27)

---

## 1. Résumé Exécutif

### Fonctionnalités Critiques Absentes de Cortex-CLI

| Fonctionnalité | Claude Code | Droid | OpenCode | Codex | Cortex-CLI |
|----------------|:-----------:|:-----:|:--------:|:-----:|:----------:|
| **Subagents/Multi-Agent** | ✅ | ✅ | ❌ | ✅ | ⚠️ cortex-agents |
| **Background Agents (Async)** | ✅ | ✅ | ❌ | ❌ | ❌ |
| **Chrome/Browser Integration** | ✅ | ❌ | ❌ | ❌ | ❌ |
| **Custom Slash Commands** | ✅ | ✅ | ✅ | ❌ | ✅ /commands |
| **Plan Mode (Read-only)** | ✅ | ✅ | ✅ | ✅ | ⚠️ Partiel |
| **Undo/Redo Commands** | ✅ | ❌ | ✅ | ✅ | ✅ /undo /redo |
| **Session Sharing/Teleport** | ✅ | ❌ | ✅ | ❌ | ✅ cortex-share |
| **IDE Integrations** | ✅ | ✅ | ✅ | ✅ | ✅ ACP |
| **Spec Mode** | ❌ | ✅ | ❌ | ❌ | ❌ |
| **Question Tool** | ❌ | ❌ | ✅ | ❌ | ❌ |
| **LSP Integration** | ❌ | ❌ | ✅ | ❌ | ✅ cortex-lsp |

---

## 2. Claude Code - Fonctionnalités Manquantes

### 2.1 Subagents (Multi-Agent Orchestration) 🔴 CRITIQUE

**Description:** Système permettant de créer des agents spécialisés qui s'exécutent en parallèle.

**Fonctionnalités de Claude Code:**
```bash
# Définition via --agents flag
claude --agents '{
  "code-reviewer": {
    "description": "Expert code reviewer",
    "prompt": "You are a senior code reviewer...",
    "tools": ["Read", "Grep", "Glob"],
    "model": "sonnet"
  }
}'

# Ou via fichiers ~/.claude/agents/reviewer.md
```

**Capacités:**
- Définition dynamique via JSON ou fichiers Markdown
- Isolation de contexte par subagent
- Attribution de modèle et outils spécifiques par subagent
- Exécution automatique ou explicite
- **Background agents**: Ctrl+B pour lancer en arrière-plan

**Statut Cortex-CLI:** ❌ Non implémenté

---

### 2.2 Chrome/Browser Integration 🟠 IMPORTANT

**Description:** Automatisation du navigateur intégrée directement dans Claude Code.

```bash
claude --chrome  # Active l'intégration Chrome
claude --no-chrome  # Désactive
```

**Capacités:**
- Web automation et testing
- Remplissage de formulaires
- Screenshots automatiques
- Extraction de données web

**Statut Cortex-CLI:** ❌ Non implémenté

---

### 2.3 Session Teleport (Web Sessions) 🟡 UTILE

**Description:** Transfert de sessions entre terminal local et interface web claude.ai.

```bash
# Créer une session web depuis le terminal
claude --remote "Fix the login bug"

# Récupérer une session web dans le terminal local  
claude --teleport
```

**Statut Cortex-CLI:** ❌ Non implémenté

---

### 2.4 System Prompt Customization 🟠 IMPORTANT

**Description:** Personnalisation complète du system prompt.

```bash
# Remplacer entièrement le prompt système
claude --system-prompt "You are a Python expert"

# Charger depuis un fichier
claude -p --system-prompt-file ./custom-prompt.txt "query"

# Ajouter au prompt existant (préserve les capacités par défaut)
claude --append-system-prompt "Always use TypeScript"

# Charger additions depuis fichier
claude -p --append-system-prompt-file ./extra-rules.txt "query"
```

**Statut Cortex-CLI:** ⚠️ Partiel (seulement via config, pas de flags CLI)

---

### 2.5 Fork Session 🟡 UTILE

**Description:** Créer une nouvelle session à partir d'un point de conversation existant.

```bash
claude --resume abc123 --fork-session
```

**Statut Cortex-CLI:** ❌ Non implémenté

---

### 2.6 Permission Prompt Tool 🟡 UTILE

**Description:** Outil MCP pour gérer les prompts de permission en mode non-interactif.

```bash
claude -p --permission-prompt-tool mcp_auth_tool "query"
```

**Statut Cortex-CLI:** ❌ Non implémenté

---

### 2.7 Max Budget USD 🟡 UTILE

**Description:** Limite de budget en dollars pour les appels API.

```bash
claude -p --max-budget-usd 5.00 "query"
```

**Statut Cortex-CLI:** ❌ Non implémenté

---

### 2.8 Max Turns Limit 🟡 UTILE

**Description:** Limiter le nombre de tours agentiques.

```bash
claude -p --max-turns 3 "query"
```

**Statut Cortex-CLI:** ❌ Non implémenté

---

### 2.9 Init Hooks & Maintenance Hooks 🟠 IMPORTANT

**Description:** Hooks de setup et maintenance automatiques.

```bash
claude --init  # Run Setup hooks et démarre le mode interactif
claude --init-only  # Run Setup hooks et exit
claude --maintenance  # Run Setup hooks avec trigger maintenance
```

**Statut Cortex-CLI:** ❌ Non implémenté

---

### 2.10 Plugin Directory Support 🟡 UTILE

**Description:** Charger des plugins depuis des répertoires externes.

```bash
claude --plugin-dir ./my-plugins
```

**Statut Cortex-CLI:** ❌ Non implémenté

---

### 2.11 Fallback Model 🟡 UTILE

**Description:** Modèle de secours automatique quand le modèle par défaut est surchargé.

```bash
claude -p --fallback-model sonnet "query"
```

**Statut Cortex-CLI:** ❌ Non implémenté

---

### 2.12 Reasoning Effort Configuration 🟡 UTILE

**Description:** Configuration de l'effort de raisonnement pour les modèles qui le supportent.

```toml
model_reasoning_effort = "medium"  # low, medium, high
model_reasoning_summary = "concise"
```

**Statut Cortex-CLI:** ❌ Non implémenté

---

## 3. Droid (Factory.ai) - Fonctionnalités Manquantes

### 3.1 Specification Mode 🔴 CRITIQUE

**Description:** Mode planification qui génère un plan détaillé avant l'implémentation.

**Fonctionnement:**
- Activé automatiquement pour les tâches complexes
- Génère un plan structuré sans écrire de code
- L'utilisateur peut réviser et approuver le plan
- Puis l'implémentation démarre

**Avantages:**
- Meilleure compréhension avant action
- Réduction des erreurs d'implémentation
- Communication claire des changements planifiés

**Statut Cortex-CLI:** ❌ Non implémenté

---

### 3.2 Custom Slash Commands ✅ IMPLÉMENTÉ

**Description:** Commandes personnalisées définies en Markdown ou scripts exécutables.

**Localisation:**
- Projet: `<repo>/.cortex/commands/`
- Personnel: `~/.cortex/commands/`

**Format Markdown:**
```markdown
---
description: Send a code review checklist
argument-hint: <branch-name>
---

Please review `$ARGUMENTS` and summarize any merge blockers.

- Highlight security concerns
- Suggest follow-up tasks
```

**Format Executable:**
```bash
#!/usr/bin/env bash
set -euo pipefail
echo "Preparing $1"
npm install && npm run lint
```

**Gestion via TUI:**
- `/commands` - Ouvre le gestionnaire
- `R` - Recharger les commandes
- `I` - Importer depuis `.claude` ou `.agents`

**Statut Cortex-CLI:** ✅ Implémenté via `cortex-commands`

---

### 3.3 Custom Droids (Subagents) ⚠️ PARTIEL

**Description:** Subagents réutilisables définis en Markdown.

**Localisation:**
- Projet: `<repo>/.cortex/agents/`
- Personnel: `~/.cortex/agents/`

**Format:**
```markdown
---
name: code-reviewer
description: Reviews diffs for correctness risks
model: inherit  # ou claude-sonnet-4-5-20250929
reasoningEffort: high  # low, medium, high
tools: ["Read", "LS", "Grep", "Glob"]  # ou "read-only" category
---

You are the team's senior reviewer...
```

**Catégories d'outils:**
- `read-only`: Read, LS, Grep, Glob
- `edit`: Create, Edit, ApplyPatch
- `execute`: Execute
- `web`: WebSearch, FetchUrl
- `mcp`: Outils MCP dynamiques

**Gestion via TUI:**
- `/droids` - Ouvre le gestionnaire
- Création guidée via wizard
- Import depuis Claude Code agents

**Statut Cortex-CLI:** ❌ Non implémenté

---

### 3.4 Code Review Workflow Structuré 🟠 IMPORTANT

**Description:** Workflow `/review` avec plusieurs modes.

**Modes de review:**
1. **Review against base branch** - Comparaison PR-style
2. **Review uncommitted changes** - Changes locaux (staged, unstaged, untracked)
3. **Review a commit** - Commit spécifique
4. **Custom review instructions** - Critères personnalisés

**Niveaux de sévérité:**
- `[P0]` - Critique, bloque la release
- `[P1]` - Urgent, à corriger rapidement
- `[P2]` - Normal, à corriger éventuellement
- `[P3]` - Low priority, nice-to-have

**Format de sortie:**
- Titre clair (≤80 caractères)
- Explication du problème
- Fichier et numéros de ligne
- Niveau de priorité
- Suggestion de fix

**Statut Cortex-CLI:** ⚠️ Partiel via `cortex-review` mais sans workflow interactif

---

### 3.5 Live Progress Updates pour Tasks 🟡 UTILE

**Description:** Le Task tool stream le progrès en temps réel.

- Affiche les tool calls en cours
- Montre les résultats intermédiaires
- Updates de TodoWrite visibles en live

**Statut Cortex-CLI:** ❌ Non implémenté

---

### 3.6 Jira/Notion/Slack Integration 🟡 UTILE

**Description:** Lecture automatique de contexte depuis liens collés.

```
> implement the feature described in this Jira ticket: 
  https://company.atlassian.net/browse/PROJ-123
```

**Intégrations supportées:**
- Jira (via lien)
- Notion pages
- Slack threads
- GitHub Issues/PRs

**Statut Cortex-CLI:** ⚠️ Partiel (GitHub via `cortex pr`, pas Jira/Notion/Slack)

---

### 3.7 Mode Switching (Shift+Tab) 🟡 UTILE

**Description:** Basculer entre modes avec Shift+Tab dans le TUI.

- Plan mode / Build mode toggle
- Indicateur visuel du mode actif

**Statut Cortex-CLI:** ❌ Non implémenté

---

## 4. OpenCode - Fonctionnalités Manquantes

### 4.1 Question Tool 🟠 IMPORTANT

**Description:** Outil permettant au LLM de poser des questions à l'utilisateur pendant l'exécution.

**Capacités:**
- Poser des questions à choix multiples
- Recueillir les préférences utilisateur
- Clarifier les instructions ambiguës
- Proposer des choix d'implémentation

**Format:**
- Header de la question
- Texte de la question
- Liste d'options
- Possibilité de réponse personnalisée

**Statut Cortex-CLI:** ❌ Non implémenté

---

### 4.2 Undo/Redo Commands 🔴 CRITIQUE

**Description:** Annuler et refaire les changements avec commandes simples.

```bash
/undo  # Annule les derniers changements, restaure le prompt original
/redo  # Refait les changements annulés
```

**Avantages:**
- UX simple et intuitive
- Pas besoin de git revert manuel
- Permet d'itérer rapidement sur le prompt

**Statut Cortex-CLI:** ⚠️ Partiel via `cortex-ghost` mais pas de commandes `/undo` `/redo`

---

### 4.3 Plan Mode (Tab Toggle) 🔴 CRITIQUE

**Description:** Mode qui désactive la capacité de modifier les fichiers.

- Suggère COMMENT implémenter au lieu d'implémenter
- Switch via touche Tab
- Indicateur visuel en bas à droite

**Workflow typique:**
1. Tab vers Plan mode
2. Décrire la feature voulue
3. Recevoir un plan détaillé
4. Itérer sur le plan (feedback, images)
5. Tab vers Build mode
6. "Sounds good! Go ahead."

**Statut Cortex-CLI:** ❌ Non implémenté

---

### 4.4 Session Sharing 🟡 UTILE

**Description:** Partager une conversation avec l'équipe.

```bash
/share  # Génère un lien vers la conversation
```

**Produit:** Lien public vers la conversation (ex: opencode.ai/s/4XP1fce5)

**Statut Cortex-CLI:** ❌ Non implémenté

---

### 4.5 LSP Integration Avancée 🟠 IMPORTANT

**Description:** Intégration complète avec les Language Server Protocol.

**Opérations supportées:**
- `goToDefinition` - Aller à la définition
- `findReferences` - Trouver les références
- `hover` - Info au survol
- `documentSymbol` - Symboles du document
- `workspaceSymbol` - Symboles du workspace
- `goToImplementation` - Aller à l'implémentation
- `prepareCallHierarchy` - Préparer hiérarchie d'appels
- `incomingCalls` - Appels entrants
- `outgoingCalls` - Appels sortants

**Statut Cortex-CLI:** ⚠️ Partiel via `cortex-lsp` mais pas toutes les opérations

---

### 4.6 Custom Tools Definition 🟠 IMPORTANT

**Description:** Définir ses propres outils dans la config.

**Format de configuration:**
```json
{
  "$schema": "https://opencode.ai/config.json",
  "permission": {
    "edit": "deny",
    "bash": "ask",
    "webfetch": "allow",
    "mymcp_*": "ask"  // Wildcards supportés
  }
}
```

**Statut Cortex-CLI:** ⚠️ Partiel (via MCP, pas de custom tools natifs)

---

### 4.7 TodoWrite/TodoRead Tools 🟡 UTILE

**Description:** Outils dédiés pour gérer les listes de tâches.

- `todowrite` - Créer/mettre à jour les tâches
- `todoread` - Lire l'état actuel des tâches

**Usage:** Pour organiser les tâches multi-étapes complexes.

**Statut Cortex-CLI:** ⚠️ Dans le système, mais pas d'outils dédiés visibles

---

### 4.8 Themes and Keybinds Customization 🟡 UTILE

**Description:** Personnalisation poussée de l'interface.

- Choix de thèmes
- Keybinds personnalisables
- Code formatters configurables

**Statut Cortex-CLI:** ⚠️ Partiel via config, mais pas de `/themes` ou `/keybinds`

---

### 4.9 Init Command avec AGENTS.md 🟠 IMPORTANT

**Description:** Commande `/init` qui analyse le projet et crée un fichier AGENTS.md.

```bash
/init  # Analyse le projet, crée AGENTS.md
```

**AGENTS.md contient:**
- Structure du projet
- Patterns de code utilisés
- Commandes de build/test
- Conventions d'équipe

**Statut Cortex-CLI:** ❌ Non implémenté (pas de `/init`)

---

## 5. OpenAI Codex - Fonctionnalités Manquantes

(Ces fonctionnalités ont déjà été documentées dans RECOMMANDATIONS.MD, voici un résumé des plus importantes)

### 5.1 Network Proxy Avancé ✅ IMPLÉMENTÉ

**Description:** Proxy réseau avec politiques de sécurité.

- Protection SSRF complète
- Patterns de domaines (wildcards `*`, `**`)
- Modes réseau (Full, Limited, Disabled)
- DNS rebinding protection

**Statut Cortex-CLI:** ✅ Implémenté via `cortex-network-proxy`

---

### 5.2 Shell Snapshot System ✅ IMPLÉMENTÉ

**Description:** Capture de l'état du shell pour restauration rapide.

- Variables, fonctions, aliases, options
- Évite le rechargement de .bashrc/.zshrc
- Performance améliorée

**Statut Cortex-CLI:** ✅ Implémenté via `cortex-shell-snapshot`

---

### 5.3 TUI Backtracking ✅ IMPLÉMENTÉ

**Description:** Navigation dans l'historique de conversation avec undo granulaire.

- Esc (1x) → Prime le mode
- Esc (2x) → Ouvre l'overlay
- ←/→ → Naviguer dans les messages
- Enter → Confirmer le rollback

**Statut Cortex-CLI:** ✅ Implémenté via `cortex-tui/backtrack.rs`

---

### 5.4 Collaboration Modes 🟡 UTILE

**Description:** Modes de comportement prédéfinis.

- Plan mode (lecture seule)
- Code mode (défaut)
- Pair Programming mode
- Execute mode

**Statut Cortex-CLI:** ❌ Non implémenté

---

### 5.5 Starlark Execution Policy 🟡 UTILE

**Description:** Politiques d'exécution basées sur Starlark.

**Décisions:**
- `Allow` - Exécution sans approbation
- `Prompt` - Demande d'approbation
- `Forbidden` - Bloqué

**Statut Cortex-CLI:** ❌ Non implémenté

---

## 6. Priorisation des Améliorations

### 🔴 Priorité 1 - Critique (Impact majeur sur la productivité)

| Fonctionnalité | Source | Effort | Impact |
|----------------|--------|--------|--------|
| Subagents/Multi-Agent | Claude Code, Droid, Codex | Élevé | Très élevé |
| Custom Slash Commands | Claude Code, Droid, OpenCode | Moyen | Élevé |
| Custom Droids | Droid | Moyen | Élevé |
| Plan Mode | OpenCode, Droid, Codex | Moyen | Élevé |
| Undo/Redo Commands | OpenCode, Codex | Moyen | Élevé |
| Network Proxy | Codex | Élevé | Élevé |

### 🟠 Priorité 2 - Important (Améliore significativement l'UX)

| Fonctionnalité | Source | Effort | Impact |
|----------------|--------|--------|--------|
| Specification Mode | Droid | Moyen | Moyen |
| Chrome/Browser Integration | Claude Code | Élevé | Moyen |
| Question Tool | OpenCode | Moyen | Moyen |
| LSP Integration Avancée | OpenCode | Moyen | Moyen |
| Code Review Workflow | Droid | Moyen | Moyen |
| Init Hooks | Claude Code | Bas | Moyen |
| /init avec AGENTS.md | OpenCode | Moyen | Moyen |
| Shell Snapshot | Codex | Moyen | Moyen |
| TUI Backtracking | Codex | Moyen | Moyen |

### 🟡 Priorité 3 - Utile (Nice-to-have)

| Fonctionnalité | Source | Effort | Impact |
|----------------|--------|--------|--------|
| Session Sharing/Teleport | Claude Code, OpenCode | Moyen | Bas |
| Max Budget USD | Claude Code | Bas | Bas |
| Max Turns Limit | Claude Code | Bas | Bas |
| Fallback Model | Claude Code | Bas | Bas |
| Fork Session | Claude Code | Moyen | Bas |
| Plugin Directory | Claude Code | Moyen | Bas |
| Themes/Keybinds | OpenCode | Moyen | Bas |
| Reasoning Effort Config | Claude Code | Bas | Bas |
| Collaboration Modes | Codex | Moyen | Bas |
| Starlark Exec Policy | Codex | Élevé | Bas |

---

## 7. Tableau Comparatif Complet

### 7.1 Features CLI de Base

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

### 7.2 Features Avancées

| Feature | Cortex-CLI | Claude Code | Droid | OpenCode | Codex |
|---------|:----------:|:-----------:|:-----:|:--------:|:-----:|
| Subagents | ❌ | ✅ | ✅ | ❌ | ✅ |
| Background agents | ❌ | ✅ | ✅ | ❌ | ❌ |
| Custom slash commands | ❌ | ✅ | ✅ | ✅ | ✅ |
| Plan mode | ❌ | ✅ | ✅ | ✅ | ✅ |
| Undo/redo | ⚠️ | ✅ | ❌ | ✅ | ✅ |
| Session sharing | ❌ | ✅ | ❌ | ✅ | ✅ |
| Browser integration | ❌ | ✅ | ❌ | ❌ | ❌ |
| Question tool | ❌ | ❌ | ❌ | ✅ | ❌ |
| LSP advanced | ⚠️ | ❌ | ❌ | ✅ | ✅ |
| Spec mode | ❌ | ❌ | ✅ | ❌ | ❌ |
| Network proxy | ❌ | ❌ | ❌ | ❌ | ✅ |
| Shell snapshot | ❌ | ❌ | ❌ | ❌ | ✅ |
| TUI backtracking | ❌ | ❌ | ❌ | ❌ | ✅ |

### 7.3 Configuration & Personnalisation

| Feature | Cortex-CLI | Claude Code | Droid | OpenCode | Codex |
|---------|:----------:|:-----------:|:-----:|:--------:|:-----:|
| System prompt override | ⚠️ | ✅ | ✅ | ✅ | ✅ |
| System prompt append | ❌ | ✅ | ✅ | ✅ | ✅ |
| Per-tool permissions | ❌ | ✅ | ❌ | ✅ | ✅ |
| Max budget | ❌ | ✅ | ❌ | ❌ | ❌ |
| Max turns | ❌ | ✅ | ❌ | ❌ | ❌ |
| Fallback model | ❌ | ✅ | ❌ | ❌ | ❌ |
| Plugin support | ❌ | ✅ | ❌ | ❌ | ❌ |
| Themes | ❌ | ❌ | ❌ | ✅ | ❌ |
| Custom keybinds | ❌ | ❌ | ❌ | ✅ | ❌ |
| Reasoning effort | ❌ | ✅ | ✅ | ❌ | ❌ |

### 7.4 Intégrations Externes

| Feature | Cortex-CLI | Claude Code | Droid | OpenCode | Codex |
|---------|:----------:|:-----------:|:-----:|:--------:|:-----:|
| VS Code | ⚠️ | ✅ | ✅ | ✅ | ✅ |
| JetBrains | ❌ | ✅ | ✅ | ❌ | ❌ |
| GitHub Actions | ✅ | ✅ | ✅ | ❌ | ❌ |
| Jira | ❌ | ❌ | ✅ | ❌ | ❌ |
| Notion | ❌ | ❌ | ✅ | ❌ | ❌ |
| Slack | ❌ | ❌ | ✅ | ❌ | ❌ |
| Linear | ❌ | ❌ | ✅ | ❌ | ❌ |

---

## Légende

- ✅ = Implémenté complètement
- ⚠️ = Implémenté partiellement
- ❌ = Non implémenté

---

*Document généré le 2026-01-27*
*Dernière mise à jour: 2026-01-27*
*Sources: docs.anthropic.com, docs.factory.ai, opencode.ai, github.com/openai/codex*

---

## 8. Nouvelles Découvertes - Mise à jour 2026-01-27

Cette section contient les fonctionnalités supplémentaires découvertes lors de l'analyse approfondie des concurrents.

### 8.1 Claude Code - Fonctionnalités Additionnelles

#### 8.1.1 Hook Events System 🔴 CRITIQUE

**Description:** Système de hooks complet avec 11 types d'événements différents.

**Événements supportés:**
| Événement | Description |
|-----------|-------------|
| `PreToolUse` | S'exécute avant les appels d'outils (peut les bloquer) |
| `PermissionRequest` | S'exécute lors d'une demande de permission (peut allow/deny) |
| `PostToolUse` | S'exécute après les appels d'outils |
| `UserPromptSubmit` | S'exécute quand l'utilisateur soumet un prompt |
| `Notification` | S'exécute lors des notifications |
| `Stop` | S'exécute quand Claude termine sa réponse |
| `SubagentStop` | S'exécute quand une tâche de subagent termine |
| `PreCompact` | S'exécute avant une opération de compaction |
| `Setup` | S'exécute avec `--init`, `--init-only`, ou `--maintenance` |
| `SessionStart` | S'exécute au démarrage ou reprise de session |
| `SessionEnd` | S'exécute à la fin de session |

**Exemple de hook:**
```json
{
  "hooks": {
    "PostToolUse": [
      {
        "matcher": "Edit|Write",
        "hooks": [
          {
            "type": "command",
            "command": "npx prettier --write \"$file_path\""
          }
        ]
      }
    ]
  }
}
```

**Cas d'usage:**
- Formatage automatique après édition
- Notifications personnalisées
- Logging de conformité
- Protection de fichiers sensibles

**Statut Cortex-CLI:** ⚠️ Partiel via `cortex-hooks` mais pas tous les événements

---

#### 8.1.2 Parallel Task Execution (Async Workflows) 🔴 CRITIQUE

**Description:** Exécution parallèle de subagents avec gestion en arrière-plan.

**Fonctionnement:**
- Ctrl+B pour lancer un subagent en arrière-plan
- `/tasks` pour vérifier le statut des agents en cours
- Affichage du progrès et utilisation des ressources

**Cas d'usage idéaux:**
- Recherche et analyse
- Génération de documentation
- Audits de sécurité
- Tâches longues sans besoin d'input immédiat

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 8.1.3 Tasks System (Session-Scoped) 🟠 IMPORTANT

**Description:** Système de gestion de tâches évoluant du simple "Todo" vers des tâches session-scoped.

**Capacités:**
- Gestion des dépendances complexes
- Exécution parallèle de tâches
- Spécifications persistantes au-delà d'une session
- Gestion implicite des tâches simples

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 8.1.4 Plugin Marketplace 🟠 IMPORTANT

**Description:** Marketplace officiel de plugins avec installation en une commande.

**Fonctionnalités:**
- Installation via `claude plugins install <name>`
- Plugins validés par Anthropic
- Ex: "Superpowers" - enforce TDD et planning structuré

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 8.1.5 @ Mentions et Fuzzy File Search 🟡 UTILE

**Description:** Système de mentions pour ajouter rapidement du contexte.

**Usage:**
- `@` ouvre une recherche fuzzy sur les fichiers du workspace
- Tab/Enter pour insérer le chemin dans le message
- Support des répertoires en plus des fichiers

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 8.1.6 Web Search Tool 🟠 IMPORTANT

**Description:** Outil de recherche web intégré (opt-in).

**Configuration:**
```toml
[features]
web_search_request = true

[sandbox_workspace_write]
network_access = true
```

**Statut Cortex-CLI:** ⚠️ Partiel (via MCP, pas intégré nativement)

---

#### 8.1.7 Prompt Editor (Ctrl+G) 🟡 UTILE

**Description:** Édition de prompts longs dans un éditeur externe.

- Ctrl+G ouvre $VISUAL ou $EDITOR
- Facilite l'écriture de prompts complexes

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 8.1.8 Setting Sources Control 🟡 UTILE

**Description:** Contrôle granulaire des sources de configuration.

```bash
claude --setting-sources user,project
# Ignore local settings
```

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 8.1.9 JSON Schema Output 🟠 IMPORTANT

**Description:** Obtenir des outputs JSON validés contre un schema.

```bash
claude -p --json-schema '{"type":"object","properties":{...}}' "query"
```

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 8.1.10 Betas Headers 🟡 UTILE

**Description:** Activer des fonctionnalités beta via headers API.

```bash
claude --betas interleaved-thinking
```

**Statut Cortex-CLI:** ❌ Non implémenté

---

### 8.2 Droid (Factory.ai) - Fonctionnalités Additionnelles

#### 8.2.1 /share Command 🟠 IMPORTANT

**Description:** Partager la session actuelle avec les membres de l'organisation.

- Copie l'URL de partage dans le presse-papiers
- Permet la collaboration sur les sessions

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 8.2.2 Autonomy Levels System 🔴 CRITIQUE

**Description:** Système de niveaux d'autonomie pour contrôler les permissions.

| Niveau | Description | Permissions |
|--------|-------------|-------------|
| (défaut) | Read-only reconnaissance | Lecture, git diffs, inspection |
| `--auto low` | Safe edits | Créer/éditer fichiers, formatters |
| `--auto medium` | Local development | Install deps, build/test, git commits |
| `--auto high` | CI/CD & orchestration | Git push, deploy scripts |
| `--skip-permissions-unsafe` | Sandboxes only | Aucune limite |

**Usage:**
```bash
droid exec --auto medium "run tests and fix issues"
```

**Statut Cortex-CLI:** ⚠️ Partiel via `cortex-execpolicy`

---

#### 8.2.3 Delegation URL 🟡 UTILE

**Description:** Déléguer des sessions à Slack ou Linear.

```bash
droid exec --delegation-url <slack-or-linear-url> "task"
```

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 8.2.4 /statusline Command 🟡 UTILE

**Description:** Configurer une status line personnalisée.

- Peut importer PS1 depuis la config shell
- Affichage d'informations contextuelles

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 8.2.5 /create-skill Command 🟠 IMPORTANT

**Description:** Créer des skills personnalisées directement depuis le CLI.

- Flow guidé pour la création
- Exemples et best practices intégrés

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 8.2.6 /readiness-report Command 🟠 IMPORTANT

**Description:** Générer un rapport de préparation agent.

- Analyse la configuration
- Vérifie les prérequis
- Suggestions d'amélioration

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 8.2.7 /rewind-conversation Command 🟠 IMPORTANT

**Description:** Annuler les changements récents dans la session.

- Permet de revenir en arrière dans la conversation
- Plus granulaire que undo simple

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 8.2.8 Bash Mode (!) 🟡 UTILE

**Description:** Mode bash rapide avec toggle.

- Press `!` quand l'input est vide
- Exécute des commandes shell sans interprétation AI
- Prompt change de `>` à `$`
- Esc pour retourner au mode normal

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 8.2.9 Session Search 🟡 UTILE

**Description:** Recherche dans le sélecteur de sessions.

- Trouver rapidement des sessions passées
- Filtrage par mots-clés

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 8.2.10 Image Compression 🟡 UTILE

**Description:** Compression automatique des images avant upload.

- Réduit la bande passante
- Limite configurable pour éviter les erreurs 413

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 8.2.11 /wrapped Command 🟡 UTILE

**Description:** Statistiques annuelles d'utilisation (Year-in-Review).

- Usage de Droid
- Badges gagnés
- Préférences de modèles
- Métriques de session

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 8.2.12 MCP Tools Individual Enable/Disable 🟡 UTILE

**Description:** Activer/désactiver des outils MCP individuellement par serveur.

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 8.2.13 Context Utilization Setting 🟡 UTILE

**Description:** Afficher un indicateur d'utilisation des tokens dans la status bar.

**Statut Cortex-CLI:** ❌ Non implémenté

---

### 8.3 OpenCode - Fonctionnalités Additionnelles

#### 8.3.1 Multi-Session Support 🟠 IMPORTANT

**Description:** Exécuter plusieurs agents en parallèle sur le même projet.

- Sessions indépendantes
- Pas de conflit de contexte

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 8.3.2 75+ Model Providers 🟠 IMPORTANT

**Description:** Support de plus de 75 providers de modèles via Models.dev.

- Claude, GPT, Gemini, modèles locaux
- GitHub Copilot login
- ChatGPT Plus/Pro login

**Statut Cortex-CLI:** ⚠️ Partiel via cortex-ollama et cortex-lmstudio

---

#### 8.3.3 Desktop App (Beta) 🟡 UTILE

**Description:** Application desktop native en plus du terminal.

- macOS, Windows, Linux
- Interface graphique complète

**Statut Cortex-CLI:** ❌ Non implémenté (cortex-gui existe mais différent)

---

#### 8.3.4 Privacy-First Architecture 🟡 UTILE

**Description:** Architecture qui ne stocke aucune donnée code ou contexte.

- Adapté aux environnements sensibles
- Pas de télémétrie sur le code

**Statut Cortex-CLI:** ⚠️ À vérifier

---

#### 8.3.5 Zen (Optimized Models) 🟡 UTILE

**Description:** Set de modèles optimisés et validés pour les coding agents.

- Benchmarkés spécifiquement pour coding
- Performance consistante

**Statut Cortex-CLI:** ❌ Non implémenté

---

### 8.4 OpenAI Codex - Fonctionnalités Additionnelles

#### 8.4.1 Codex Cloud 🔴 CRITIQUE

**Description:** Exécution de tâches dans le cloud avec environnements dédiés.

```bash
codex cloud exec --env ENV_ID "task"
codex cloud exec --env ENV_ID --attempts 3 "task"
```

**Capacités:**
- Best-of-N runs (1-4 attempts)
- Environnements configurables
- Application des changements en local

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 8.4.2 Resume System Avancé 🟠 IMPORTANT

**Description:** Reprise de sessions avec options avancées.

```bash
codex resume          # Picker interactif
codex resume --all    # Toutes les sessions
codex resume --last   # Dernière session
codex resume <ID>     # Session spécifique
```

**Statut Cortex-CLI:** ⚠️ Partiel via cortex-resume

---

#### 8.4.3 Approval Modes 🟠 IMPORTANT

**Description:** Modes d'approbation configurables via `/approvals`.

| Mode | Description |
|------|-------------|
| Auto (défaut) | Lecture/édition dans le working directory |
| Read-only | Mode consultatif, pas de modifications |
| Full Access | Accès complet machine + réseau |

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 8.4.4 Skills System 🟠 IMPORTANT

**Description:** Capacités riches auto-découvertes.

- Non exécutables manuellement
- Chargées automatiquement selon contexte
- Création via `/skills create`

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 8.4.5 Double-Escape Rewind 🟡 UTILE

**Description:** Double Esc pour éditer le message précédent.

- Esc une fois : prime le mode
- Esc deux fois : éditer message précédent
- Continuer Esc : remonter dans le transcript
- Enter : fork depuis ce point

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 8.4.6 Queue Follow-up Prompts (Tab) 🟡 UTILE

**Description:** Tab pour mettre en queue un prompt de suivi pendant l'exécution.

- Enter : injecter instructions dans le tour actuel
- Tab : queue pour le prochain tour

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 8.4.7 RULES.md Support 🟠 IMPORTANT

**Description:** Fichier de règles distinctes du AGENTS.md.

- Règles de comportement
- Contraintes de projet
- Conventions d'équipe

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 8.4.8 --add-dir Flag 🟡 UTILE

**Description:** Exposer des répertoires additionnels en écriture.

```bash
codex --cd apps/frontend --add-dir ../backend --add-dir ../shared
```

**Statut Cortex-CLI:** ❌ Non implémenté

---

---

## 9. Tableau Comparatif Mis à Jour

### 9.1 Nouvelles Fonctionnalités Découvertes

| Fonctionnalité | Claude Code | Droid | OpenCode | Codex | Cortex-CLI |
|----------------|:-----------:|:-----:|:--------:|:-----:|:----------:|
| **Hook Events System** | ✅ 11 events | ✅ | ❌ | ❌ | ⚠️ |
| **Async Parallel Tasks** | ✅ | ✅ | ❌ | ❌ | ❌ |
| **Session-Scoped Tasks** | ✅ | ❌ | ❌ | ❌ | ❌ |
| **Plugin Marketplace** | ✅ | ❌ | ❌ | ❌ | ❌ |
| **@ Mentions Search** | ✅ | ✅ | ❌ | ✅ | ❌ |
| **JSON Schema Output** | ✅ | ❌ | ❌ | ❌ | ❌ |
| **Autonomy Levels** | ❌ | ✅ | ❌ | ✅ | ⚠️ |
| **/share Command** | ✅ | ✅ | ✅ | ❌ | ❌ |
| **Readiness Report** | ❌ | ✅ | ❌ | ❌ | ❌ |
| **Create Skill Wizard** | ❌ | ✅ | ❌ | ✅ | ❌ |
| **Multi-Session Support** | ❌ | ❌ | ✅ | ❌ | ❌ |
| **75+ Model Providers** | ❌ | ❌ | ✅ | ❌ | ⚠️ |
| **Cloud Execution** | ❌ | ✅ | ❌ | ✅ | ❌ |
| **RULES.md Support** | ❌ | ❌ | ❌ | ✅ | ❌ |
| **Bash Mode Toggle** | ❌ | ✅ | ❌ | ❌ | ❌ |
| **Image Compression** | ❌ | ✅ | ❌ | ❌ | ❌ |
| **Year Wrapped Stats** | ❌ | ✅ | ❌ | ❌ | ❌ |

---

## 10. Nouvelles Priorisations

### 🔴 Priorité 1 Additionnelle

| Fonctionnalité | Source | Effort | Impact |
|----------------|--------|--------|--------|
| Hook Events System complet | Claude Code | Élevé | Très élevé |
| Async Parallel Tasks | Claude Code, Droid | Élevé | Très élevé |
| Autonomy Levels System | Droid, Codex | Moyen | Élevé |
| Codex Cloud Execution | Codex | Élevé | Élevé |

### 🟠 Priorité 2 Additionnelle

| Fonctionnalité | Source | Effort | Impact |
|----------------|--------|--------|--------|
| /share Command | Claude Code, Droid, OpenCode | Moyen | Moyen |
| JSON Schema Output | Claude Code | Moyen | Moyen |
| Readiness Report | Droid | Moyen | Moyen |
| Multi-Session Support | OpenCode | Élevé | Moyen |
| RULES.md Support | Codex | Bas | Moyen |
| Skills System | Codex, Droid | Moyen | Moyen |

### 🟡 Priorité 3 Additionnelle

| Fonctionnalité | Source | Effort | Impact |
|----------------|--------|--------|--------|
| @ Mentions Search | Claude Code, Droid | Moyen | Bas |
| Bash Mode Toggle | Droid | Bas | Bas |
| Image Compression | Droid | Bas | Bas |
| Prompt Editor (Ctrl+G) | Claude Code | Bas | Bas |
| Year Wrapped Stats | Droid | Moyen | Bas |
| --add-dir Flag | Codex | Bas | Bas |
| Queue Follow-up (Tab) | Codex | Bas | Bas |

---

## 11. Résumé des Gaps Critiques

### Fonctionnalités les Plus Demandées (par nombre de concurrents)

1. **Plan/Spec Mode** - 4/4 concurrents (Claude Code, Droid, OpenCode, Codex)
2. **Subagents/Multi-Agent** - 3/4 concurrents (Claude Code, Droid, Codex)
3. **Custom Slash Commands** - 3/4 concurrents (Claude Code, Droid, OpenCode)
4. **Hook Events System** - 2/4 concurrents (Claude Code, Droid)
5. **Session Sharing** - 3/4 concurrents (Claude Code, Droid, OpenCode)
6. **Undo/Redo/Rewind** - 3/4 concurrents (Claude Code, OpenCode, Codex)
7. **Autonomy Levels** - 2/4 concurrents (Droid, Codex)

### Fonctionnalités Uniques par Concurrent

**Claude Code uniquement:**
- Plugin Marketplace
- Chrome/Browser Integration
- Session Teleport
- JSON Schema Output
- Betas Headers

**Droid uniquement:**
- Jira/Notion/Slack Integration
- Year Wrapped Statistics
- Statusline Customization
- Delegation URL

**OpenCode uniquement:**
- Multi-Session Parallel
- 75+ Model Providers via Models.dev
- Privacy-First Architecture
- Zen Optimized Models

**Codex uniquement:**
- Codex Cloud Execution
- RULES.md Support
- Starlark Execution Policy
- Shell Snapshot System

---

## 12. Nouvelles Découvertes - Mise à jour 2026-01-27 (Session 2)

Cette section contient les fonctionnalités supplémentaires découvertes lors de l'analyse approfondie des concurrents (deuxième session d'analyse).

### 12.1 Claude Code - Fonctionnalités Additionnelles (Session 2)

#### 12.1.1 Prompt-Based Hooks 🟠 IMPORTANT

**Description:** Hooks basés sur des prompts LLM pour des décisions contextuelles intelligentes.

**Configuration:**
```json
{
  "hooks": {
    "Stop": [
      {
        "hooks": [
          {
            "type": "prompt",
            "prompt": "Evaluate if Claude should stop: $ARGUMENTS. Check if all tasks are complete."
          }
        ]
      }
    ]
  }
}
```

**Capacités:**
- Évaluation intelligente par LLM (Haiku) au lieu de scripts bash
- Réponse JSON structurée avec décision et raison
- Idéal pour décisions contextuelles complexes
- Support pour Stop, SubagentStop, UserPromptSubmit, PreToolUse

**Statut Cortex-CLI:** ❌ Non implémenté (hooks Cortex ne supportent que les commandes shell)

---

#### 12.1.2 Plugin Hooks Integration 🟠 IMPORTANT

**Description:** Les plugins peuvent fournir leurs propres hooks qui se fusionnent avec les hooks utilisateur.

**Structure:**
- Fichier `hooks/hooks.json` dans le plugin
- Variable `${CLAUDE_PLUGIN_ROOT}` pour les chemins
- Exécution parallèle avec hooks utilisateur

**Statut Cortex-CLI:** ❌ Non implémenté (cortex-plugins existe mais pas d'intégration hooks)

---

#### 12.1.3 PostToolUseFailure Event 🟡 UTILE

**Description:** Hook qui s'exécute après l'échec d'un outil (distinct de PostToolUse).

**Usage:** Permet de gérer les erreurs d'outils de manière spécifique (retry, fallback, notification).

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 12.1.4 SubagentStart Event 🟡 UTILE

**Description:** Hook qui s'exécute quand un subagent démarre.

**Usage:** Initialisation, logging, injection de contexte initial.

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 12.1.5 Checkpointing System 🟠 IMPORTANT

**Description:** Système de points de sauvegarde pour revenir à des états précédents.

**Fonctionnement:**
- Sauvegarde automatique de l'état de la conversation
- Possibilité de rollback vers des checkpoints
- Préservation du contexte et des fichiers modifiés

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 12.1.6 Skills Frontmatter Hooks 🟡 UTILE

**Description:** Définir des hooks directement dans les skills via frontmatter YAML.

```yaml
---
name: secure-operations
description: Perform operations with security checks
hooks:
  PreToolUse:
    - matcher: "Bash"
      hooks:
        - type: command
          command: "./scripts/security-check.sh"
---
```

**Option `once`:** Exécuter le hook une seule fois par session.

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 12.1.7 CLAUDE_ENV_FILE for Session Variables 🟡 UTILE

**Description:** Persister des variables d'environnement pour toute la session.

```bash
#!/bin/bash
if [ -n "$CLAUDE_ENV_FILE" ]; then
  echo 'export NODE_ENV=production' >> "$CLAUDE_ENV_FILE"
  echo 'export API_KEY=your-api-key' >> "$CLAUDE_ENV_FILE"
fi
```

**Usage:** Les variables sont disponibles dans tous les appels bash suivants de la session.

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 12.1.8 allowManagedHooksOnly Enterprise Setting 🟡 UTILE

**Description:** Paramètre entreprise pour bloquer les hooks utilisateur/projet/plugin.

**Usage:** Sécurité renforcée en environnement entreprise.

**Statut Cortex-CLI:** ❌ Non implémenté

---

### 12.2 Droid (Factory.ai) - Fonctionnalités Additionnelles (Session 2)

#### 12.2.1 Import Claude Code Subagents 🟠 IMPORTANT

**Description:** Importer des agents existants depuis `.claude/agents/` comme custom droids.

**Processus:**
1. `/droids` → Press **I**
2. Scan des répertoires Claude Code (projet et personnel)
3. Mapping automatique des métadonnées et outils
4. Création de fichiers `.md` dans `~/.factory/droids/`

**Avantages:**
- Migration facile depuis Claude Code
- Réutilisation d'agents existants
- Pas besoin de réécrire les prompts

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 12.2.2 Droid Shield (Secret Detection) 🔴 CRITIQUE

**Description:** Détection automatique de secrets dans le code.

**Capacités:**
- Détection d'API keys, mots de passe, tokens
- Algorithme de détection configurable
- Activation automatique selon les patterns
- Actions recommandées en cas de détection

**Statut Cortex-CLI:** ⚠️ Partiel via `cortex-secrets` mais pas de "shield" proactif

---

#### 12.2.3 reasoningEffort Configuration per Droid 🟡 UTILE

**Description:** Configurer l'effort de raisonnement par droid.

```yaml
---
name: deep-analyzer
model: claude-sonnet-4-5-20250929
reasoningEffort: high
---
```

**Niveaux:** low, medium, high (doit être compatible avec le modèle).

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 12.2.4 Tool Categories for Droids 🟡 UTILE

**Description:** Catégories prédéfinies d'outils pour les droids.

| Category | Tools | Purpose |
|----------|-------|---------|
| `read-only` | Read, LS, Grep, Glob | Safe analysis |
| `edit` | Create, Edit, ApplyPatch | Code modifications |
| `execute` | Execute | Shell execution |
| `web` | WebSearch, FetchUrl | Internet research |
| `mcp` | Dynamic | MCP tools |

**Usage:** `tools: read-only` au lieu de lister chaque outil.

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 12.2.5 Live Progress Updates for Tasks 🟠 IMPORTANT

**Description:** Le Task tool affiche le progrès en temps réel.

**Affichage:**
- Tool calls en cours
- Résultats intermédiaires
- TodoWrite updates live

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 12.2.6 Factory Bridge (Local Machine Connection) 🟠 IMPORTANT

**Description:** Connecter Factory web à une machine locale.

**Fonctionnalités:**
- Exécution de commandes CLI locales
- Gestion des processus locaux
- Intégration avec workflow de développement

**Statut Cortex-CLI:** ⚠️ Partiel via `cortex serve`

---

#### 12.2.7 Remote Workspaces 🟠 IMPORTANT

**Description:** Lancer des workspaces distants pour les sessions.

**Fonctionnalités:**
- Setup scripts personnalisés
- Connexion sécurisée
- Environments configurables

**Statut Cortex-CLI:** ❌ Non implémenté

---

### 12.3 OpenCode - Fonctionnalités Additionnelles (Session 2)

#### 12.3.1 Subtask Boolean for Commands 🟡 UTILE

**Description:** Forcer une commande à s'exécuter comme subagent.

```json
{
  "command": {
    "analyze": {
      "subtask": true
    }
  }
}
```

**Avantage:** Préserve le contexte principal en isolant l'exécution.

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 12.3.2 Shell Output in Command Templates 🟡 UTILE

**Description:** Injecter la sortie de commandes shell dans les templates.

```markdown
---
description: Analyze test coverage
---

Here are the current test results:
!`npm test`

Based on these results, suggest improvements.
```

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 12.3.3 File References in Commands (@) 🟡 UTILE

**Description:** Inclure des fichiers dans les commandes via `@`.

```markdown
---
description: Review component
---

Review the component in @src/components/Button.tsx.
```

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 12.3.4 Positional Arguments ($1, $2, $3) 🟡 UTILE

**Description:** Arguments positionnels dans les commandes personnalisées.

```markdown
Create a file named $1 in the directory $2 with content: $3
```

**Usage:** `/create-file config.json src "{ \"key\": \"value\" }"`

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 12.3.5 Agent Attachment Mode 🟡 UTILE

**Description:** Se connecter à un backend agent en cours d'exécution.

```bash
opencode attach
```

**Usage:** Rejoindre une session agent depuis un autre terminal.

**Statut Cortex-CLI:** ❌ Non implémenté

---

### 12.4 OpenAI Codex - Fonctionnalités Additionnelles (Session 2)

#### 12.4.1 /review Built-in Command 🔴 CRITIQUE

**Description:** Commande de review intégrée avec plusieurs modes.

**Modes:**
1. **Review against base branch** - Comparaison PR-style avec upstream
2. **Review uncommitted changes** - Staged, unstaged, untracked
3. **Review a commit** - Commit spécifique par SHA
4. **Custom review instructions** - Critères personnalisés

**Configuration:** `review_model` dans `config.toml` pour override le modèle.

**Statut Cortex-CLI:** ⚠️ Partiel via `cortex-review` mais pas de commande TUI intégrée

---

#### 12.4.2 Codex SDK for Automation 🟠 IMPORTANT

**Description:** SDK pour intégrer Codex dans des workflows automatisés.

**Fonctionnalités:**
- API programmatique
- Intégration CI/CD
- Scripts personnalisés

**Statut Cortex-CLI:** ❌ Non implémenté (API existe mais pas de SDK)

---

#### 12.4.3 /fork Command 🟡 UTILE

**Description:** Créer un fork de la session actuelle.

**Usage:** Expérimenter différentes approches sans perdre l'état actuel.

**Statut Cortex-CLI:** ⚠️ Partiel via `/fork` mais fonctionnalité limitée

---

#### 12.4.4 Inject vs Queue Prompts (Enter/Tab) 🟡 UTILE

**Description:** Distinguer injection immédiate vs mise en queue.

- **Enter** pendant l'exécution: Injecter instructions dans le tour actuel
- **Tab** pendant l'exécution: Queue pour le prochain tour

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 12.4.5 Native Rust Implementation 🟡 UTILE

**Description:** Codex CLI réécrit en Rust pour performance et sécurité.

**Avantages:**
- Performance améliorée
- Sécurité renforcée
- Cross-platform stability
- Terminal UI amélioré

**Statut Cortex-CLI:** ✅ Déjà en Rust

---

#### 12.4.6 Best-of-N Cloud Runs 🟠 IMPORTANT

**Description:** Lancer plusieurs tentatives en parallèle dans le cloud.

```bash
codex cloud exec --env ENV_ID --attempts 3 "task"
```

**Capacités:**
- 1-4 tentatives parallèles
- Sélection du meilleur résultat
- Idéal pour tâches non-déterministes

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 12.4.7 Environment Variables from SessionStart 🟡 UTILE

**Description:** Variables d'environnement persistantes via hooks SessionStart.

**Similaire à:** CLAUDE_ENV_FILE de Claude Code.

**Statut Cortex-CLI:** ❌ Non implémenté

---

---

## 13. Tableau Comparatif Mis à Jour (Session 2)

### 13.1 Nouvelles Fonctionnalités Découvertes (Session 2)

| Fonctionnalité | Claude Code | Droid | OpenCode | Codex | Cortex-CLI |
|----------------|:-----------:|:-----:|:--------:|:-----:|:----------:|
| **Prompt-Based Hooks** | ✅ | ❌ | ❌ | ❌ | ❌ |
| **Plugin Hooks Integration** | ✅ | ❌ | ❌ | ❌ | ❌ |
| **PostToolUseFailure Event** | ✅ | ❌ | ❌ | ❌ | ❌ |
| **Checkpointing System** | ✅ | ❌ | ❌ | ❌ | ❌ |
| **Skills Frontmatter Hooks** | ✅ | ❌ | ❌ | ❌ | ❌ |
| **Session Env Persistence** | ✅ | ❌ | ❌ | ✅ | ❌ |
| **Import Claude Agents** | ❌ | ✅ | ❌ | ❌ | ❌ |
| **Secret Detection Shield** | ❌ | ✅ | ❌ | ❌ | ⚠️ |
| **Reasoning Effort per Droid** | ❌ | ✅ | ❌ | ❌ | ❌ |
| **Tool Categories** | ❌ | ✅ | ❌ | ❌ | ❌ |
| **Live Task Progress** | ❌ | ✅ | ❌ | ❌ | ❌ |
| **Factory Bridge** | ❌ | ✅ | ❌ | ❌ | ⚠️ |
| **Remote Workspaces** | ❌ | ✅ | ❌ | ❌ | ❌ |
| **Subtask Boolean** | ❌ | ❌ | ✅ | ❌ | ❌ |
| **Shell Output in Templates** | ❌ | ❌ | ✅ | ❌ | ❌ |
| **File References (@)** | ✅ | ✅ | ✅ | ✅ | ❌ |
| **Positional Args ($1,$2)** | ❌ | ❌ | ✅ | ❌ | ❌ |
| **/review Built-in** | ❌ | ❌ | ❌ | ✅ | ⚠️ |
| **Codex SDK** | ❌ | ❌ | ❌ | ✅ | ❌ |
| **Best-of-N Cloud Runs** | ❌ | ❌ | ❌ | ✅ | ❌ |

---

## 14. Nouvelles Priorisations (Session 2)

### 🔴 Priorité 1 Additionnelle (Session 2)

| Fonctionnalité | Source | Effort | Impact |
|----------------|--------|--------|--------|
| /review Built-in Command | Codex | Moyen | Élevé |
| Secret Detection Shield | Droid | Moyen | Élevé |
| Checkpointing System | Claude Code | Élevé | Élevé |
| Live Task Progress | Droid | Moyen | Élevé |

### 🟠 Priorité 2 Additionnelle (Session 2)

| Fonctionnalité | Source | Effort | Impact |
|----------------|--------|--------|--------|
| Prompt-Based Hooks | Claude Code | Moyen | Moyen |
| Import Claude Agents | Droid | Moyen | Moyen |
| Remote Workspaces | Droid | Élevé | Moyen |
| Best-of-N Cloud Runs | Codex | Élevé | Moyen |
| Codex SDK | Codex | Moyen | Moyen |
| File References (@) | Multiple | Bas | Moyen |

### 🟡 Priorité 3 Additionnelle (Session 2)

| Fonctionnalité | Source | Effort | Impact |
|----------------|--------|--------|--------|
| PostToolUseFailure Event | Claude Code | Bas | Bas |
| SubagentStart Event | Claude Code | Bas | Bas |
| Session Env Persistence | Claude Code, Codex | Bas | Bas |
| Reasoning Effort per Droid | Droid | Bas | Bas |
| Tool Categories | Droid | Bas | Bas |
| Subtask Boolean | OpenCode | Bas | Bas |
| Shell Output in Templates | OpenCode | Bas | Bas |
| Positional Arguments | OpenCode | Bas | Bas |

---

## 15. Résumé des Gaps Critiques (Session 2)

### Fonctionnalités Manquantes les Plus Importantes

1. **Système de Checkpointing** - Permet de revenir à des états précédents de la conversation
2. **Live Task Progress** - Affichage en temps réel de l'avancement des tâches
3. **Secret Detection Shield** - Protection proactive contre les fuites de secrets
4. **/review Built-in** - Commande de review intégrée avec plusieurs modes
5. **Prompt-Based Hooks** - Décisions contextuelles intelligentes via LLM
6. **File References (@)** - Inclusion facile de fichiers dans les messages

### Observations Clés

1. **Claude Code** a le système de hooks le plus avancé avec support de prompts LLM
2. **Droid** excelle dans la gestion des subagents et l'import depuis autres outils
3. **OpenCode** a des fonctionnalités de templating avancées pour les commandes
4. **Codex** a une architecture cloud unique avec best-of-N runs

### Recommandations Immédiates

1. Implémenter `/review` comme commande TUI intégrée
2. Ajouter le support des références de fichiers `@` dans l'input
3. Étendre le système de hooks avec plus d'événements
4. Ajouter un système de checkpointing pour undo avancé
5. Améliorer l'affichage du progrès des tâches en temps réel

---

*Mise à jour effectuée le 2026-01-27 (Session 2)*
*Sources consultées: code.claude.com/docs, docs.factory.ai, opencode.ai/docs, developers.openai.com/codex*

---

## 16. Nouvelles Découvertes - Mise à jour 2026-01-27 (Session 3)

Cette section contient les fonctionnalités supplémentaires découvertes lors de l'analyse approfondie des concurrents (troisième session d'analyse).

### 16.1 Claude Code - Fonctionnalités Additionnelles (Session 3)

#### 16.1.1 Async Messaging for Background Agents 🔴 CRITIQUE

**Description:** Les subagents peuvent notifier l'agent principal de manière asynchrone (introduit en v2.0.64).

**Fonctionnement:**
- Les agents en arrière-plan peuvent envoyer des notifications
- L'agent principal est alerté quand un subagent a besoin d'attention
- Coordination implicite entre agents parallèles

**Cas d'usage:**
- Monitoring de logs en continu
- Attente de builds longues
- Processus de validation asynchrones

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 16.1.2 Context Window Auto-Compaction 🟠 IMPORTANT

**Description:** Compaction automatique du contexte à 64-75% d'utilisation (au lieu de 90%+).

**Avantages:**
- "Completion buffer" pour le raisonnement
- Moins d'interruptions pendant les opérations
- Meilleure qualité de raisonnement

**Commande manuelle:** `/compact [prompt]` pour compresser avec un résumé personnalisé.

**Statut Cortex-CLI:** ⚠️ Partiel via `cortex-compact` mais pas d'auto-compaction intelligent

---

#### 16.1.3 /tasks Command for Background Management 🟠 IMPORTANT

**Description:** Commande dédiée pour voir le statut des agents en arrière-plan.

**Affichage:**
- Liste des agents actifs
- Progrès de chaque agent
- Utilisation des ressources (tokens, temps)

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 16.1.4 Routing Decision Framework for Subagents 🟠 IMPORTANT

**Description:** Framework explicite de décision pour le dispatch des tâches.

**Modes de dispatch:**
| Mode | Condition | Risque |
|------|-----------|--------|
| Parallel | 3+ tâches non-liées, pas d'état partagé | Merge conflicts |
| Sequential | Dépendances entre tâches, fichiers partagés | Temps perdu |
| Background | Recherche/analyse, pas de modifications | Oubli des résultats |

**Configuration via CLAUDE.md:**
```markdown
## Routing Rules
- Parallel when: 3+ unrelated tasks with no shared state
- Sequential when: Tasks have dependencies or share files
- Background when: Research tasks that don't modify files
```

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 16.1.5 --disable-slash-commands Flag 🟡 UTILE

**Description:** Désactiver toutes les skills et slash commands pour une session.

```bash
claude --disable-slash-commands
```

**Usage:** Environnements restreints ou débogage.

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 16.1.6 --fork-session Flag 🟡 UTILE

**Description:** Créer un nouveau session ID lors de la reprise d'une session.

```bash
claude --resume abc123 --fork-session
```

**Usage:** Expérimenter sans modifier l'historique de la session originale.

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 16.1.7 --ide Auto-Connect Flag 🟡 UTILE

**Description:** Connexion automatique à l'IDE si exactement un IDE valide est disponible.

```bash
claude --ide
```

**Statut Cortex-CLI:** ⚠️ Partiel (connexion manuelle possible)

---

#### 16.1.8 --include-partial-messages Flag 🟡 UTILE

**Description:** Inclure les événements de streaming partiels dans la sortie.

```bash
claude -p --output-format stream-json --include-partial-messages "query"
```

**Usage:** Debugging avancé et intégration fine.

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 16.1.9 --no-session-persistence Flag 🟡 UTILE

**Description:** Désactiver la persistence des sessions (pas de sauvegarde sur disque).

```bash
claude -p --no-session-persistence "query"
```

**Usage:** Sessions éphémères, CI/CD, environnements sensibles.

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 16.1.10 --strict-mcp-config Flag 🟡 UTILE

**Description:** Utiliser uniquement les serveurs MCP du fichier config spécifié.

```bash
claude --strict-mcp-config --mcp-config ./mcp.json
```

**Usage:** Isolation des serveurs MCP, environnements contrôlés.

**Statut Cortex-CLI:** ❌ Non implémenté

---

### 16.2 Droid (Factory.ai) - Fonctionnalités Additionnelles (Session 3)

#### 16.2.1 /compress Command 🟠 IMPORTANT

**Description:** Compresser la session et migrer vers une nouvelle avec un résumé.

```bash
/compress [prompt]
```

**Fonctionnement:**
- Crée un résumé de la conversation
- Démarre une nouvelle session avec le contexte compressé
- Préserve les informations essentielles

**Statut Cortex-CLI:** ⚠️ Partiel via `cortex-compact` mais pas `/compress`

---

#### 16.2.2 /favorite Command 🟡 UTILE

**Description:** Marquer la session actuelle comme favorite.

```bash
/favorite
```

**Usage:** Retrouver facilement les sessions importantes.

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 16.2.3 /terminal-setup Command 🟡 UTILE

**Description:** Configurer les keybindings du terminal pour Shift+Enter.

```bash
/terminal-setup
```

**Usage:** Améliorer l'expérience de saisie multi-ligne.

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 16.2.4 Stream Formats Avancés 🟠 IMPORTANT

**Description:** Multiples formats de sortie pour l'intégration.

**Formats supportés:**
| Format | Description |
|--------|-------------|
| `text` | Texte brut (défaut) |
| `json` | JSON structuré |
| `stream-json` | JSON streamé ligne par ligne |
| `stream-jsonrpc` | JSON-RPC pour multi-turn |

**Input format:** `--input-format stream-jsonrpc` pour conversations multi-turn.

**Statut Cortex-CLI:** ⚠️ Partiel (json et text, pas stream-jsonrpc)

---

#### 16.2.5 --spec-model et --spec-reasoning-effort 🟠 IMPORTANT

**Description:** Configurer un modèle différent pour le mode spécification.

```bash
droid exec --use-spec --spec-model claude-sonnet-4-5-20250929 --spec-reasoning-effort high
```

**Usage:** Utiliser un modèle plus puissant pour la planification.

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 16.2.6 Linear Integration 🔴 CRITIQUE

**Description:** Intégration native avec Linear pour la gestion de tickets.

**Fonctionnalités:**
- Mention `@Factory` dans les commentaires
- Assignation de tickets à des Droids
- Updates en temps réel du progrès
- Création automatique de PRs

**Workflow:**
1. Assigner un ticket à Factory
2. Un Droid est provisionné avec contexte complet
3. Le Droid code, teste et crée une PR
4. Review automatique du code

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 16.2.7 MCP Registry Browser 🟡 UTILE

**Description:** Browser interactif pour 40+ serveurs MCP pré-configurés.

**Accès:** `/mcp` → "Add from Registry"

**Serveurs disponibles:**
- Linear, Sentry, Notion, Stripe, Vercel
- GitHub, GitLab, Jira
- Et 30+ autres

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 16.2.8 Cloud Session Sync 🟠 IMPORTANT

**Description:** Synchronisation des sessions entre devices.

**Configuration:** Via `/settings` → Cloud Session Sync

**Statut Cortex-CLI:** ❌ Non implémenté

---

### 16.3 OpenCode - Fonctionnalités Additionnelles (Session 3)

#### 16.3.1 /init Command avec AGENTS.md Auto-génération 🔴 CRITIQUE

**Description:** Analyse le projet et génère automatiquement AGENTS.md.

```bash
/init
```

**Contenu généré:**
- Structure du projet
- Patterns de code détectés
- Commandes de build/test
- Conventions découvertes

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 16.3.2 Multiple AGENTS.md Support 🟠 IMPORTANT

**Description:** Support de fichiers AGENTS.md à plusieurs niveaux.

**Hiérarchie:**
1. `~/.config/opencode/AGENTS.md` - Règles globales personnelles
2. `<project>/AGENTS.md` - Règles du projet
3. `<project>/.opencode/AGENTS.md` - Règles locales

**Précédence:** Les fichiers plus spécifiques ont priorité.

**Statut Cortex-CLI:** ⚠️ Partiel (support CLAUDE.md mais pas multiple)

---

#### 16.3.3 Compatibilité Claude Code 🟡 UTILE

**Description:** Compatible avec les fichiers CLAUDE.md et .claude/.

**Détection automatique:**
- AGENTS.md (OpenCode natif)
- CLAUDE.md (Claude Code)
- .agents/AGENTS.md
- .claude/CLAUDE.md

**Statut Cortex-CLI:** ⚠️ Partiel

---

#### 16.3.4 /connect Command 🟡 UTILE

**Description:** Connecter des providers de modèles via la commande.

```bash
/connect
```

**Processus:**
1. Sélectionner le provider
2. Entrer les API keys
3. Configuration automatique

**Statut Cortex-CLI:** ⚠️ Partiel via config manuelle

---

#### 16.3.5 /models Command 🟡 UTILE

**Description:** Voir les modèles disponibles du provider connecté.

```bash
/models
```

**Statut Cortex-CLI:** ⚠️ Partiel via `/model`

---

#### 16.3.6 OpenCode Zen Models 🟠 IMPORTANT

**Description:** Ensemble de modèles optimisés et validés pour les coding agents.

**Caractéristiques:**
- Benchmarkés spécifiquement pour le coding
- Performance vérifiée
- Recommandés pour des résultats cohérents

**Statut Cortex-CLI:** ❌ Non implémenté

---

### 16.4 OpenAI Codex - Fonctionnalités Additionnelles (Session 3)

#### 16.4.1 Sandbox Modes Avancés 🔴 CRITIQUE

**Description:** Modes de sandbox granulaires pour le filesystem et le réseau.

**Modes disponibles:**
| Mode | Description |
|------|-------------|
| `read-only` | Lecture seule, pas d'écriture |
| `workspace-write` | Écriture dans le repo courant et /tmp |
| `danger-full-access` | Écriture n'importe où (⚠️ dangereux) |

**Flags:**
```bash
codex --sandbox read-only
codex --sandbox workspace-write
codex --full-auto  # Force workspace-write + skip approvals
```

**Network Policy:**
- Désactivation du réseau par défaut dans sandbox
- Protection SSRF intégrée
- DNS rebinding protection

**Statut Cortex-CLI:** ⚠️ Partiel via `cortex-sandbox` mais pas tous les modes

---

#### 16.4.2 MicroVM Isolation 🔴 CRITIQUE

**Description:** Isolation via microVMs pour l'exécution cloud.

**Caractéristiques:**
- Chaque session dans sa propre microVM
- Isolation complète du host
- Ressources dédiées
- Cleanup automatique après session

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 16.4.3 CVE-2025-59532 Security Patch 🔴 CRITIQUE

**Description:** Protection contre la vulnérabilité de bypass du sandbox.

**Problème résolu:**
- Bug dans la logique de configuration des chemins
- Model-generated cwd traité comme writable root
- Permettait des écritures arbitraires hors du workspace

**Solution (v0.39.0+):**
- Sandbox boundary basé sur le répertoire de démarrage de l'utilisateur
- Validation stricte des chemins

**Statut Cortex-CLI:** ⚠️ À vérifier (audit de sécurité nécessaire)

---

#### 16.4.4 --dangerously-bypass-approvals-and-sandbox Flag 🟡 UTILE

**Description:** Désactive complètement les approbations et le sandboxing.

```bash
codex --dangerously-bypass-approvals-and-sandbox
```

**⚠️ Usage:** Uniquement dans des environnements avec sandbox externe (Docker, etc.).

**Statut Cortex-CLI:** ⚠️ Partiel via `--skip-permissions`

---

#### 16.4.5 GPT-5-Codex-Mini Model 🟠 IMPORTANT

**Description:** Modèle optimisé pour le coding via Codex CLI.

**Caractéristiques:**
- Plus léger que GPT-5-Codex
- Optimisé pour les tâches de code
- Accessible uniquement via Codex CLI

**Statut Cortex-CLI:** N/A (modèle propriétaire OpenAI)

---

#### 16.4.6 Agent Loop Architecture 🟠 IMPORTANT

**Description:** Architecture documentée du "agent loop" pour l'extensibilité.

**Composants:**
1. User Input → Prompt
2. Model Inference → Response/Tool Call
3. Tool Execution → Result
4. Loop ou Final Output

**Avantages:**
- Base pour Codex CLI, Codex Cloud, VS Code Extension
- Protocole extensible ("wire protocol")
- Support multi-langages (JS, Python, Rust)

**Statut Cortex-CLI:** ⚠️ Architecture similaire mais pas documentée publiquement

---

---

## 17. Tableau Comparatif Mis à Jour (Session 3)

### 17.1 Nouvelles Fonctionnalités Découvertes (Session 3)

| Fonctionnalité | Claude Code | Droid | OpenCode | Codex | Cortex-CLI |
|----------------|:-----------:|:-----:|:--------:|:-----:|:----------:|
| **Async Agent Messaging** | ✅ | ❌ | ❌ | ❌ | ❌ |
| **Auto-Compaction Intelligent** | ✅ | ✅ | ❌ | ❌ | ⚠️ |
| **/tasks Background Manager** | ✅ | ❌ | ❌ | ❌ | ❌ |
| **Routing Decision Framework** | ✅ | ❌ | ❌ | ❌ | ❌ |
| **Linear Integration** | ❌ | ✅ | ❌ | ❌ | ❌ |
| **MCP Registry Browser** | ❌ | ✅ | ❌ | ❌ | ❌ |
| **Cloud Session Sync** | ❌ | ✅ | ❌ | ❌ | ❌ |
| **Stream-JSONRPC Format** | ❌ | ✅ | ❌ | ❌ | ❌ |
| **/init Auto-AGENTS.md** | ❌ | ❌ | ✅ | ❌ | ❌ |
| **Multiple AGENTS.md** | ❌ | ❌ | ✅ | ❌ | ⚠️ |
| **Zen Optimized Models** | ❌ | ❌ | ✅ | ❌ | ❌ |
| **Sandbox Modes Avancés** | ❌ | ❌ | ❌ | ✅ | ⚠️ |
| **MicroVM Isolation** | ❌ | ❌ | ❌ | ✅ | ❌ |
| **SSRF/DNS Protection** | ❌ | ❌ | ❌ | ✅ | ❌ |
| **Agent Loop Architecture** | ❌ | ❌ | ❌ | ✅ | ⚠️ |
| **Spec Model Override** | ❌ | ✅ | ❌ | ❌ | ❌ |
| **Favorite Sessions** | ❌ | ✅ | ❌ | ❌ | ❌ |

---

## 18. Nouvelles Priorisations (Session 3)

### 🔴 Priorité 1 Additionnelle (Session 3)

| Fonctionnalité | Source | Effort | Impact |
|----------------|--------|--------|--------|
| Async Agent Messaging | Claude Code | Élevé | Très élevé |
| Linear Integration | Droid | Moyen | Élevé |
| MicroVM Isolation | Codex | Très élevé | Élevé |
| /init Auto-AGENTS.md | OpenCode | Moyen | Élevé |
| SSRF/DNS Protection | Codex | Moyen | Élevé |

### 🟠 Priorité 2 Additionnelle (Session 3)

| Fonctionnalité | Source | Effort | Impact |
|----------------|--------|--------|--------|
| Auto-Compaction Intelligent | Claude Code, Droid | Moyen | Moyen |
| /tasks Background Manager | Claude Code | Moyen | Moyen |
| Cloud Session Sync | Droid | Moyen | Moyen |
| Multiple AGENTS.md | OpenCode | Bas | Moyen |
| Sandbox Modes Avancés | Codex | Moyen | Moyen |
| Spec Model Override | Droid | Bas | Moyen |

### 🟡 Priorité 3 Additionnelle (Session 3)

| Fonctionnalité | Source | Effort | Impact |
|----------------|--------|--------|--------|
| --disable-slash-commands | Claude Code | Bas | Bas |
| --fork-session | Claude Code | Bas | Bas |
| --no-session-persistence | Claude Code | Bas | Bas |
| /favorite Sessions | Droid | Bas | Bas |
| /terminal-setup | Droid | Bas | Bas |
| MCP Registry Browser | Droid | Moyen | Bas |
| /connect Command | OpenCode | Bas | Bas |

---

## 19. Résumé des Gaps Critiques (Session 3)

### Fonctionnalités Manquantes les Plus Importantes (Session 3)

1. **Async Agent Messaging** - Communication asynchrone entre agents parallèles
2. **Linear Integration** - Intégration native avec la gestion de projets
3. **MicroVM Isolation** - Isolation de niveau production pour l'exécution cloud
4. **/init Auto-AGENTS.md** - Génération automatique de configuration projet
5. **SSRF/DNS Protection** - Sécurité réseau avancée pour le sandboxing

### Patterns Émergents

1. **Orchestration Asynchrone** - Claude Code et Droid investissent massivement dans les agents parallèles avec communication async
2. **Intégrations Projet Management** - Droid se différencie avec Linear, Jira, Notion
3. **Sécurité Sandbox** - Codex a l'approche la plus avancée avec microVMs et protection SSRF
4. **Auto-Configuration** - OpenCode excelle avec /init et génération automatique

### Recommandations Immédiates (Session 3)

1. **Sécurité:** Audit du sandbox actuel et implémentation de protection SSRF
2. **DX:** Ajouter `/init` pour la génération automatique de configuration
3. **Intégrations:** Explorer l'intégration Linear/Jira pour enterprise
4. **Async:** Concevoir l'architecture pour les agents asynchrones
5. **Cloud:** Évaluer les options d'isolation microVM pour future offre cloud

---

## 20. Statistiques Comparatives Globales

### 20.1 Fonctionnalités par Concurrent

| Concurrent | Fonctionnalités Uniques | Total Features |
|------------|------------------------|----------------|
| Claude Code | 18 | 45+ |
| Droid | 22 | 50+ |
| OpenCode | 12 | 35+ |
| Codex | 16 | 40+ |
| **Cortex-CLI** | **0** | **25-30** |

### 20.2 Gaps par Catégorie

| Catégorie | Gaps Critiques | Gaps Importants | Gaps Utiles |
|-----------|----------------|-----------------|-------------|
| Multi-Agent/Subagents | 5 | 8 | 4 |
| Sécurité/Sandbox | 4 | 3 | 2 |
| UX/TUI | 2 | 6 | 12 |
| Intégrations | 4 | 5 | 6 |
| Configuration | 2 | 4 | 8 |

### 20.3 Effort Estimé Total

| Priorité | Nombre de Features | Effort Total Estimé |
|----------|-------------------|---------------------|
| 🔴 Critique | 18 | 6-9 mois développeur |
| 🟠 Important | 24 | 4-6 mois développeur |
| 🟡 Utile | 35+ | 3-4 mois développeur |

---

*Mise à jour effectuée le 2026-01-27 (Session 3)*
*Sources consultées: code.claude.com/docs, docs.factory.ai, opencode.ai/docs, developers.openai.com/codex, web searches*

---

## 21. Nouvelles Découvertes - Mise à jour 2026-01-27 (Session 4)

Cette section contient les fonctionnalités supplémentaires découvertes lors de l'analyse approfondie des concurrents (quatrième session d'analyse).

### 21.1 Claude Code - Fonctionnalités Additionnelles (Session 4)

#### 21.1.1 Task System avec DAG et Dépendances 🔴 CRITIQUE

**Description:** Nouveau système de tâches remplaçant les "Todos" avec gestion avancée des dépendances.

**Fonctionnalités:**
- Directed Acyclic Graph (DAG) pour gestion des dépendances entre tâches
- Persistance des tâches sur le filesystem local (pas éphémères)
- Support de l'exécution parallèle de tâches indépendantes
- Hydration pattern pour continuité entre sessions
- Variable `CLAUDE_CODE_ENABLE_TASKS` pour toggle le système

**Avantages:**
- Meilleure gestion des projets multi-fichiers complexes
- Continuité garantie lors de sessions longues
- Coordination entre sessions et subagents

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 21.1.2 Async Hooks avec `async: true` 🟠 IMPORTANT

**Description:** Les hooks peuvent maintenant s'exécuter en arrière-plan sans bloquer Claude.

**Configuration:**
```json
{
  "hooks": {
    "PostToolUse": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "send-notification.sh",
            "async": true
          }
        ]
      }
    ]
  }
}
```

**Cas d'usage:**
- Logging sans impact sur performance
- Notifications asynchrones
- Side effects non-bloquants

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 21.1.3 Customizable Keybindings via `/keybindings` 🟠 IMPORTANT

**Description:** Configuration personnalisable des raccourcis clavier.

**Fonctionnalités:**
- Commande `/keybindings` pour ouvrir le gestionnaire
- Raccourcis contextuels selon le mode
- Support de combinaisons complexes (Ctrl+Shift+X)

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 21.1.4 Skills Auto-Allowed sans Permission 🟡 UTILE

**Description:** Les skills sans permissions additionnelles s'exécutent sans approbation préalable.

**Avantage:** Workflow plus fluide pour les skills read-only.

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 21.1.5 Indexed Arguments Syntax 🟡 UTILE

**Description:** Nouvelle syntaxe pour arguments indexés dans les commandes personnalisées.

**Exemple:** `$1`, `$2`, `$3` pour accéder aux arguments positionnels.

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 21.1.6 Session Forking dans VSCode 🟡 UTILE

**Description:** Fork et rewind de sessions directement depuis l'extension VSCode.

**Avantage:** Expérimentation sans perdre l'historique de la session principale.

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 21.1.7 PR Review Status dans le Footer 🟡 UTILE

**Description:** Indicateur de statut de review PR dans le footer du prompt.

**Affichage:** Visible quand une PR est en cours de review.

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 21.1.8 Arrow Key Navigation en Vim Normal Mode 🟡 UTILE

**Description:** Support des touches fléchées en mode vim normal pour navigation.

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 21.1.9 External Editor Shortcut (Ctrl+G) Amélioré 🟡 UTILE

**Description:** Raccourci amélioré pour ouvrir l'éditeur externe.

- Utilise `$VISUAL` ou `$EDITOR`
- Retour automatique au prompt après édition
- Support des prompts longs

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 21.1.10 Swarms Multi-Agent Orchestration 🔴 CRITIQUE

**Description:** Fonctionnalité "Swarms" pour orchestration de multiples agents en parallèle.

**Architecture:**
- Manager/Orchestrator coordonne les agents
- Agents spécialisés par rôle (Architect, Reviewer, Coder, etc.)
- Git worktree isolation pour éviter les conflits
- Quality gates avant merge

**Cas d'usage:**
- Projets complexes avec équipes virtuelles
- Migrations de codebase large-scale
- Développement parallèle sur plusieurs features

**Performance:** 3-8x plus rapide que l'exécution séquentielle

**Statut Cortex-CLI:** ❌ Non implémenté

---

### 21.2 Droid (Factory.ai) - Fonctionnalités Additionnelles (Session 4)

#### 21.2.1 Massively Parallel Execution 🔴 CRITIQUE

**Description:** Lancer des centaines d'agents simultanément pour des tâches à grande échelle.

**Cas d'usage:**
- Migrations across entire codebases
- Refactors massifs
- Compliance updates globales

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 21.2.2 Self-Healing Builds 🔴 CRITIQUE

**Description:** Les agents diagnostiquent et fixent automatiquement les builds échoués.

**Workflow:**
1. Détection d'échec de build en CI/CD
2. Diagnostic automatique de la cause
3. Fix automatique et re-test
4. PR avec la correction

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 21.2.3 Structured Output et Observability 🟠 IMPORTANT

**Description:** JSON event streams, logging détaillé et persistence de session pour debugging.

**Formats supportés:**
- `text` - Texte brut
- `json` - JSON structuré
- `stream-json` - JSON streamé
- `stream-jsonrpc` - JSON-RPC pour multi-turn

**Avantages:**
- Debugging complet
- Audit capabilities
- Intégration CI/CD

**Statut Cortex-CLI:** ⚠️ Partiel (json et text, pas stream-jsonrpc)

---

#### 21.2.4 Fail-Safe Permission Model 🟠 IMPORTANT

**Description:** Flags explicites pour éditions et exécution avec contrôle granulaire.

**Niveaux:**
- Read-only (défaut) - Reconnaissance seule
- `--auto low` - Éditions safe
- `--auto medium` - Development operations
- `--auto high` - CI/CD et orchestration

**Statut Cortex-CLI:** ⚠️ Partiel via `cortex-execpolicy`

---

#### 21.2.5 Context Preservation Across Tools 🟠 IMPORTANT

**Description:** Les Droids maintiennent le contexte entre différents outils et plateformes.

**Intégrations:**
- Terminal
- IDEs (VS Code, JetBrains)
- Slack
- Jira

**Statut Cortex-CLI:** ⚠️ Partiel

---

#### 21.2.6 BYOK (Bring Your Own Key) avec Fallback Local 🟠 IMPORTANT

**Description:** Support de clés API personnelles avec fallback vers modèles locaux (Ollama).

**Configuration:**
- Clés API multiples providers
- Fallback automatique si rate limited
- Support MiniMax, Anthropic, OpenAI, etc.

**Statut Cortex-CLI:** ⚠️ Partiel via cortex-ollama et cortex-lmstudio

---

#### 21.2.7 Dynamic Model Switching 🟡 UTILE

**Description:** Changement de modèle en cours de session via slash commands.

**Usage:** `/model <model-name>` pour switcher.

**Statut Cortex-CLI:** ⚠️ Partiel via `/model`

---

#### 21.2.8 Behavior Tuning via Slash Commands 🟡 UTILE

**Description:** Ajuster le comportement de l'agent en temps réel.

**Commandes:**
- `/style` - Ajuster le style de réponse
- `/verbosity` - Niveau de verbosité
- `/focus` - Focus sur un aspect particulier

**Statut Cortex-CLI:** ❌ Non implémenté

---

### 21.3 OpenCode - Fonctionnalités Additionnelles (Session 4)

#### 21.3.1 650K+ Monthly Users et 80K+ GitHub Stars 🟡 INFO

**Description:** OpenCode est devenu l'un des coding agents les plus populaires en 2026.

**Statut:** Validation de l'approche terminal-first open-source.

---

#### 21.3.2 GitHub Copilot Official Support 🔴 CRITIQUE

**Description:** GitHub a officiellement reconnu OpenCode pour utiliser Copilot en dehors des IDEs traditionnels.

**Avantages:**
- Utiliser Copilot dans le terminal
- Pas de risque de suspension de compte
- Adoption enterprise facilitée

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 21.3.3 Client/Server Architecture 🟠 IMPORTANT

**Description:** Architecture client/serveur permettant accès distant et mobile.

**Interfaces supportées:**
- TUI (Terminal)
- IDE Extensions
- Web interface
- Mobile (via server)

**Statut Cortex-CLI:** ⚠️ Partiel via `cortex serve`

---

#### 21.3.4 40+ Built-in LSP Servers 🟠 IMPORTANT

**Description:** Plus de 40 serveurs LSP intégrés pour différents langages.

**Langages supportés:**
- JavaScript/TypeScript
- Python
- Rust
- Go
- Java
- Et 35+ autres

**Avantage:** Real-time error checking et linting sans configuration.

**Statut Cortex-CLI:** ⚠️ Partiel via `cortex-lsp`

---

#### 21.3.5 Plan Agent vs Build Agent 🟠 IMPORTANT

**Description:** Deux types d'agents primaires avec permissions différentes.

| Agent | Permissions | Usage |
|-------|-------------|-------|
| Build | Full access | Développement actif |
| Plan | Read-only | Analyse et planification |

**Switch:** Tab key pour basculer entre les modes.

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 21.3.6 Explore Subagent 🟡 UTILE

**Description:** Subagent read-only pour navigation rapide dans le codebase.

**Capacités:**
- Recherche de fichiers
- Navigation de code
- Pas de modifications

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 21.3.7 General Subagent 🟡 UTILE

**Description:** Subagent polyvalent pour recherches complexes et tâches multi-étapes.

**Capacités:**
- Full tool access
- Multi-step tasks
- File modifications

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 21.3.8 @ Mention pour Invoke Subagents 🟡 UTILE

**Description:** Invoquer des subagents via `@` mention.

**Exemple:** `@explore find all authentication files`

**Statut Cortex-CLI:** ❌ Non implémenté

---

### 21.4 OpenAI Codex - Fonctionnalités Additionnelles (Session 4)

#### 21.4.1 GPT-5-Codex Model 🔴 CRITIQUE

**Description:** Modèle GPT-5 optimisé pour le software engineering.

**Capacités:**
- Real-time collaboration
- Task management across environments
- Code review avancé
- Complex project handling

**Disponibilité:** Via Codex CLI, VS Code, et Web

**Statut Cortex-CLI:** N/A (modèle propriétaire OpenAI)

---

#### 21.4.2 ChatGPT Integration sans API Key 🔴 CRITIQUE

**Description:** Les abonnés ChatGPT Plus/Pro peuvent utiliser Codex CLI sans API key séparée.

**Avantage:** Simplification de l'onboarding pour utilisateurs existants.

**Statut Cortex-CLI:** ❌ Non implémenté (pas d'équivalent)

---

#### 21.4.3 SKILL.toml Metadata 🟠 IMPORTANT

**Description:** Définir des métadonnées de skills dans un fichier SKILL.toml.

**Champs:**
- `name` - Nom de la skill
- `description` - Description
- `icon` - Icône pour affichage
- `version` - Version

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 21.4.4 Disable Web Search Header 🟡 UTILE

**Description:** Les clients peuvent explicitement désactiver la recherche web via header.

**Usage:** Contrôle granulaire sur les capacités web de l'agent.

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 21.4.5 Real-time Collaboration Tool Events 🟠 IMPORTANT

**Description:** Événements en temps réel pour coordination d'agents en cloud.

**Capacités:**
- Interruption d'agent en cours
- Coordination multi-agents
- Événements de collaboration

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 21.4.6 Enhanced Agent Controls 🟠 IMPORTANT

**Description:** Contrôles avancés pour gérer les agents en exécution.

**Fonctionnalités:**
- Interruption avant envoi d'input
- Pause/Resume d'agents
- Status monitoring

**Statut Cortex-CLI:** ⚠️ Partiel

---

#### 21.4.7 Azure OpenAI Integration 🟠 IMPORTANT

**Description:** Codex disponible via Microsoft Azure Foundry Models.

**Avantages:**
- Infrastructure Azure sécurisée
- Conformité enterprise
- Intégration avec écosystème Microsoft

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 21.4.8 Async Operation depuis Multiple Environments 🟠 IMPORTANT

**Description:** Déclencher Codex depuis terminal, VS Code, ou web de manière asynchrone.

**Capacités:**
- Open PRs automatiquement
- Refactor code
- Write tests
- Background execution

**Statut Cortex-CLI:** ⚠️ Partiel via `cortex-exec`

---

---

## 22. Tableau Comparatif Mis à Jour (Session 4)

### 22.1 Nouvelles Fonctionnalités Découvertes (Session 4)

| Fonctionnalité | Claude Code | Droid | OpenCode | Codex | Cortex-CLI |
|----------------|:-----------:|:-----:|:--------:|:-----:|:----------:|
| **Task System avec DAG** | ✅ | ❌ | ❌ | ❌ | ❌ |
| **Async Hooks** | ✅ | ❌ | ❌ | ❌ | ❌ |
| **Custom Keybindings** | ✅ | ❌ | ✅ | ❌ | ❌ |
| **Swarms Multi-Agent** | ✅ | ❌ | ❌ | ❌ | ❌ |
| **Massively Parallel Exec** | ❌ | ✅ | ❌ | ❌ | ❌ |
| **Self-Healing Builds** | ❌ | ✅ | ❌ | ❌ | ❌ |
| **GitHub Copilot Support** | ❌ | ❌ | ✅ | ❌ | ❌ |
| **40+ LSP Servers Built-in** | ❌ | ❌ | ✅ | ❌ | ⚠️ |
| **Plan/Build Agent Modes** | ✅ | ✅ | ✅ | ✅ | ❌ |
| **GPT-5-Codex Model** | ❌ | ❌ | ❌ | ✅ | N/A |
| **ChatGPT Integration** | ❌ | ❌ | ❌ | ✅ | ❌ |
| **SKILL.toml Metadata** | ❌ | ❌ | ❌ | ✅ | ❌ |
| **Real-time Collab Events** | ❌ | ❌ | ❌ | ✅ | ❌ |
| **Azure Integration** | ❌ | ❌ | ❌ | ✅ | ❌ |
| **BYOK + Local Fallback** | ❌ | ✅ | ✅ | ❌ | ⚠️ |
| **Client/Server Arch** | ❌ | ❌ | ✅ | ❌ | ⚠️ |

---

## 23. Nouvelles Priorisations (Session 4)

### 🔴 Priorité 1 Additionnelle (Session 4)

| Fonctionnalité | Source | Effort | Impact |
|----------------|--------|--------|--------|
| Task System avec DAG | Claude Code | Élevé | Très élevé |
| Swarms Multi-Agent | Claude Code | Très élevé | Très élevé |
| Massively Parallel Exec | Droid | Élevé | Très élevé |
| Self-Healing Builds | Droid | Élevé | Élevé |
| GitHub Copilot Support | OpenCode | Moyen | Élevé |

### 🟠 Priorité 2 Additionnelle (Session 4)

| Fonctionnalité | Source | Effort | Impact |
|----------------|--------|--------|--------|
| Async Hooks | Claude Code | Bas | Moyen |
| Custom Keybindings | Claude Code, OpenCode | Moyen | Moyen |
| Plan/Build Agent Modes | Multiple | Moyen | Moyen |
| 40+ LSP Servers | OpenCode | Élevé | Moyen |
| Real-time Collab Events | Codex | Moyen | Moyen |
| Azure Integration | Codex | Moyen | Moyen |
| Client/Server Architecture | OpenCode | Élevé | Moyen |
| BYOK + Local Fallback | Droid, OpenCode | Moyen | Moyen |

### 🟡 Priorité 3 Additionnelle (Session 4)

| Fonctionnalité | Source | Effort | Impact |
|----------------|--------|--------|--------|
| Skills Auto-Allowed | Claude Code | Bas | Bas |
| Indexed Arguments Syntax | Claude Code | Bas | Bas |
| Session Forking VSCode | Claude Code | Moyen | Bas |
| PR Review Status Footer | Claude Code | Bas | Bas |
| Explore Subagent | OpenCode | Moyen | Bas |
| @ Mention Subagents | OpenCode | Bas | Bas |
| SKILL.toml Metadata | Codex | Bas | Bas |
| Disable Web Search Header | Codex | Bas | Bas |
| Behavior Tuning Commands | Droid | Bas | Bas |

---

## 24. Résumé des Gaps Critiques (Session 4)

### Fonctionnalités Manquantes les Plus Importantes (Session 4)

1. **Task System avec DAG** - Gestion avancée des dépendances et persistance des tâches
2. **Swarms Multi-Agent** - Orchestration de multiples agents pour développement parallèle
3. **Massively Parallel Execution** - Centaines d'agents simultanés pour migrations
4. **Self-Healing Builds** - Diagnostic et fix automatiques des builds échoués
5. **GitHub Copilot Support** - Utilisation officielle de Copilot en terminal

### Patterns Émergents (Session 4)

1. **Scale-Out Architecture** - Les concurrents investissent massivement dans l'exécution parallèle à grande échelle
2. **DAG-Based Task Management** - Claude Code introduit une gestion de tâches sophistiquée avec dépendances
3. **Official Platform Partnerships** - GitHub reconnaît officiellement OpenCode, légitimant l'approche terminal
4. **Async Everything** - Les hooks et opérations deviennent asynchrones pour meilleure performance
5. **Multi-Model Fallback** - Support de fallback automatique entre providers et modèles locaux

### Recommandations Immédiates (Session 4)

1. **Task Management:** Implémenter un système de tâches avec DAG et persistance
2. **Parallel Execution:** Concevoir l'architecture pour exécution parallèle d'agents
3. **Self-Healing:** Ajouter diagnostic et fix automatiques pour builds CI/CD
4. **Copilot Support:** Explorer le support officiel de GitHub Copilot
5. **Async Hooks:** Ajouter support `async: true` pour hooks non-bloquants

---

## 25. Statistiques Comparatives Globales Mises à Jour

### 25.1 Fonctionnalités par Concurrent (Session 4)

| Concurrent | Fonctionnalités Uniques | Total Features |
|------------|------------------------|----------------|
| Claude Code | 22 | 55+ |
| Droid | 26 | 60+ |
| OpenCode | 16 | 45+ |
| Codex | 20 | 50+ |
| **Cortex-CLI** | **0** | **25-30** |

### 25.2 Gaps par Catégorie (Session 4)

| Catégorie | Gaps Critiques | Gaps Importants | Gaps Utiles |
|-----------|----------------|-----------------|-------------|
| Multi-Agent/Subagents | 7 | 10 | 6 |
| Sécurité/Sandbox | 5 | 4 | 3 |
| UX/TUI | 3 | 8 | 15 |
| Intégrations | 6 | 7 | 8 |
| Configuration | 3 | 6 | 10 |
| Task Management | 2 | 3 | 4 |

### 25.3 Effort Estimé Total (Session 4)

| Priorité | Nombre de Features | Effort Total Estimé |
|----------|-------------------|---------------------|
| 🔴 Critique | 23 | 9-12 mois développeur |
| 🟠 Important | 32 | 6-8 mois développeur |
| 🟡 Utile | 45+ | 4-5 mois développeur |

---

*Mise à jour effectuée le 2026-01-27 (Session 4)*
*Sources consultées: docs.anthropic.com, docs.factory.ai, opencode.ai, developers.openai.com/codex, GitHub discussions, Medium articles, Hacker News*

---

## 26. Nouvelles Découvertes - Mise à jour 2026-01-27 (Session 5)

Cette section contient les fonctionnalités supplémentaires découvertes lors de l'analyse approfondie des concurrents (cinquième session d'analyse).

### 26.1 Claude Code - Fonctionnalités Additionnelles (Session 5)

#### 26.1.1 TeammateTool / Swarms Multi-Agent 🔴 CRITIQUE

**Description:** Système de coordination multi-agents caché mais entièrement implémenté dans Claude Code (feature-flagged off).

**Fonctionnalités (13 opérations):**
- **Team Lifecycle:** Spawn teams, join/leave, team listings
- **Coordination:** Task assignment, messaging entre agents
- **Graceful Shutdown:** Terminaison propre des équipes

**Architecture:**
- **Leader:** Agent qui planifie et délègue sans coder
- **Teammates:** Agents spécialisés exécutant les tâches
- **Swarms:** Groupes d'agents pour traitement parallèle

**Activation (via claude-sneakpeek):** Outil tiers permettant d'activer le mode swarm

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 26.1.2 Task System avec DAG et Dépendances 🔴 CRITIQUE

**Description:** Système de gestion de tâches remplaçant les "Todos" avec graphe orienté acyclique (DAG).

**Fonctionnalités (v2.1.16+):**
- Directed Acyclic Graph pour dépendances entre tâches
- Persistance sur filesystem (pas éphémère)
- Exécution parallèle de tâches indépendantes
- Hydration pattern pour continuité entre sessions
- Variable `CLAUDE_CODE_ENABLE_TASKS` pour toggle

**Avantages:**
- Meilleure gestion de projets multi-fichiers
- Continuité garantie pour sessions longues
- Coordination entre sessions et subagents

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 26.1.3 Async Messaging for Background Agents 🔴 CRITIQUE

**Description:** Les subagents peuvent notifier l'agent principal de manière asynchrone (v2.0.64+).

**Fonctionnement (v2.1.17+):**
- Agents et commandes bash s'exécutent de manière concurrente
- L'agent principal est alerté par les subagents
- Coordination implicite entre agents parallèles

**Cas d'usage:**
- Monitoring de logs en continu
- Attente de builds longues
- Processus de validation asynchrones

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 26.1.4 MCP Tool Search Auto Mode 🟠 IMPORTANT

**Description:** Auto-activation des outils MCP basée sur le pourcentage du context window (v2.1.7+).

**Configuration:**
- `auto:N` syntax pour configurer le seuil (0-100%)
- Seuil par défaut: 10% du context window
- Les outils dépassant le seuil sont différés automatiquement

**Impact performance:**
- Opus 4: 49% → 74% accuracy
- Opus 4.5: 79.5% → 88.1% accuracy

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 26.1.5 Plugin System avec Search et SHA Pinning 🟠 IMPORTANT

**Description:** Système de plugins avancé avec découverte et versioning (v2.1.14+).

**Fonctionnalités:**
- Recherche dans les plugins installés
- Pin plugins à un git commit SHA spécifique
- Install counts et trust warnings dans VSCode
- Native plugin management dans VSCode (v2.1.16)

**Statut Cortex-CLI:** ⚠️ Partiel via cortex-plugins, pas de search/pinning

---

#### 26.1.6 History-Based Autocomplete en Bash Mode 🟡 UTILE

**Description:** Autocomplétion basée sur l'historique en mode bash (v2.1.14+).

**Usage:** `!` puis Tab pour autocomplétion

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 26.1.7 Setup Hook Event 🟠 IMPORTANT

**Description:** Hook déclenché via `--init`, `--init-only`, ou `--maintenance` (v2.1.10+).

**Cas d'usage:**
- Configuration automatique du repository
- Scripts de maintenance périodiques
- Setup d'environnement

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 26.1.8 Cowork GUI pour Non-Développeurs 🟡 UTILE

**Description:** Version GUI de Claude Code intégrée à Claude Desktop (Jan 2026).

**Fonctionnalités:**
- Interface graphique pour utilisateurs non-techniques
- Désigner un folder pour read/modify sans coder
- Accessible via Claude Desktop

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 26.1.9 Remote Session Browse/Resume pour OAuth Users 🟡 UTILE

**Description:** Les utilisateurs OAuth peuvent parcourir et reprendre des sessions distantes (v2.1.16+).

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 26.1.10 PlansDirectory Setting 🟡 UTILE

**Description:** Configurer un répertoire personnalisé pour les fichiers de plan (v2.1.9+).

```json
{
  "plansDirectory": ".claude/plans"
}
```

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 26.1.11 Permission Feedback on Accept 🟡 UTILE

**Description:** Possibilité de fournir un feedback lors de l'acceptation des permissions (v2.1.7+).

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 26.1.12 PreToolUse additionalContext Injection 🟠 IMPORTANT

**Description:** Les hooks PreToolUse peuvent retourner `additionalContext` pour injecter des informations dans le modèle (v2.1.9+).

**Cas d'usage:**
- Enrichir le contexte avant exécution d'outil
- Ajouter des instructions dynamiques
- Injection de métadonnées

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 26.1.13 Claude Code Analytics Admin API 🟠 IMPORTANT

**Description:** API pour accéder aux analytics d'utilisation de Claude Code (Jan 2026).

**Fonctionnalités:**
- Métriques de productivité par organisation
- Usage analytics programmatiques
- Dashboard enterprise

**Statut Cortex-CLI:** ❌ Non implémenté

---

### 26.2 Droid (Factory.ai) - Fonctionnalités Additionnelles (Session 5)

#### 26.2.1 /share Command avec Copy-to-Clipboard 🟠 IMPORTANT

**Description:** Partager la session actuelle et copier l'URL dans le presse-papiers (v0.52.0).

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 26.2.2 /create-skill Command avec Guided Flow 🟠 IMPORTANT

**Description:** Créer des skills personnalisées avec un flux guidé (v0.46.0).

**Fonctionnalités:**
- Flow interactif de création
- Exemples et best practices intégrés
- Skill tool activé en exec mode

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 26.2.3 /rename Command avec Auto-Generated Names 🟡 UTILE

**Description:** Renommer les sessions avec génération automatique basée sur le contenu (v0.46.0).

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 26.2.4 /statusline Command avec PS1 Import 🟡 UTILE

**Description:** Configurer une status line personnalisée, importable depuis PS1 shell (v0.44.0).

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 26.2.5 Bulk MCP Tool Management 🟡 UTILE

**Description:** Gérer plusieurs outils MCP en même temps via ToolsOverviewView (v0.44.0).

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 26.2.6 /wrapped Command - Year-in-Review Stats 🟡 UTILE

**Description:** Statistiques annuelles d'utilisation (v0.41.0).

**Métriques affichées:**
- Usage de Droid
- Badges gagnés
- Préférences de modèles
- Métriques de session

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 26.2.7 Batched Tool Permissions 🟠 IMPORTANT

**Description:** Afficher un seul prompt de permission pour les tool calls parallèles (v0.41.0).

**Avantage:** Moins d'interruptions lors d'opérations parallèles.

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 26.2.8 Multi-Option Spec Mode 🟠 IMPORTANT

**Description:** Le mode spec peut présenter plusieurs options d'implémentation (v0.40.0).

**Fonctionnement:**
- Présentation de plusieurs approches
- L'utilisateur sélectionne son choix
- Implémentation basée sur la sélection

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 26.2.9 Settings File Hot-Watching 🟡 UTILE

**Description:** Les settings se rechargent automatiquement quand le fichier change (v0.40.0).

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 26.2.10 Stop Hook avec Decision/Reason 🟡 UTILE

**Description:** Support de decision et reason pour le Stop hook (v0.40.0).

**Compatibilité:** Conforme à la spec Claude Code.

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 26.2.11 Claude Code Hooks Auto-Migration 🟠 IMPORTANT

**Description:** Détection et import automatiques des hooks depuis Claude Code CLI (v0.26.3).

**Fonctionnalités:**
- Smart translation (`bash_tool` → `Execute`, `CLAUDE_CWD` → `DROID_CWD`)
- Prévention des duplicatas
- Tracking de l'état de migration

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 26.2.12 @ Suggestions avec Folders 🟡 UTILE

**Description:** Les suggestions @ incluent les dossiers en plus des fichiers (v0.26.3).

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 26.2.13 Skills System Claude Code-Compatible 🟠 IMPORTANT

**Description:** Support des skills `.factory/skills` compatible avec Claude Code (v0.26.0).

**Fonctionnalités:**
- Format compatible Claude Code
- Découverte dynamique
- Modules prompt-based réutilisables

**Statut Cortex-CLI:** ❌ Non implémenté

---

### 26.3 OpenCode - Fonctionnalités Additionnelles (Session 5)

#### 26.3.1 Agent Attach à Backend Distant 🟠 IMPORTANT

**Description:** Se connecter à un backend OpenCode en cours d'exécution (`opencode attach`).

**Usage:**
```bash
# Démarrer le serveur backend
opencode serve --port 4096

# Attacher le TUI depuis un autre terminal
opencode attach http://localhost:4096
```

**Cas d'usage:**
- Accès mobile/web via serveur local
- Éviter les temps de démarrage MCP à chaque run

**Statut Cortex-CLI:** ⚠️ Partiel via `cortex serve`

---

#### 26.3.2 ACP (Agent Client Protocol) Server 🟠 IMPORTANT

**Description:** Serveur ACP communiquant via stdin/stdout en nd-JSON.

```bash
opencode acp --port 4096
```

**Statut Cortex-CLI:** ⚠️ Partiel via ACP cortex

---

#### 26.3.3 GitHub Agent avec Install/Run 🔴 CRITIQUE

**Description:** Agent GitHub pour automatisation des repositories.

**Commandes:**
- `opencode github install` - Installer l'agent dans le repo
- `opencode github run` - Exécuter l'agent (typiquement via GitHub Actions)

**Fonctionnalités:**
- Configuration automatique du workflow
- Token management
- Event mocking

**Statut Cortex-CLI:** ⚠️ Partiel via intégrations existantes

---

#### 26.3.4 MCP OAuth Management 🟡 UTILE

**Description:** Gestion OAuth pour serveurs MCP.

**Commandes:**
- `opencode mcp auth [name]` - Authentifier avec OAuth
- `opencode mcp auth list` - Lister les serveurs OAuth
- `opencode mcp logout [name]` - Supprimer credentials
- `opencode mcp debug <name>` - Debug OAuth issues

**Statut Cortex-CLI:** ⚠️ Partiel

---

#### 26.3.5 Session Export/Import 🟡 UTILE

**Description:** Exporter et importer des sessions.

```bash
opencode export [sessionID]  # Export en JSON
opencode import session.json  # Import local
opencode import https://opncd.ai/s/abc123  # Import depuis URL
```

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 26.3.6 Web Interface avec mDNS Discovery 🟡 UTILE

**Description:** Interface web avec découverte mDNS.

```bash
opencode web --mdns --port 4096
```

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 26.3.7 Stats Command avec Filtering 🟡 UTILE

**Description:** Statistiques d'utilisation détaillées.

**Options:**
- `--days` - Stats pour les N derniers jours
- `--tools` - Nombre d'outils à afficher
- `--models` - Breakdown par modèle
- `--project` - Filtrer par projet

**Statut Cortex-CLI:** ⚠️ Partiel via `/cost`

---

#### 26.3.8 Environment Variables Extensives 🟡 UTILE

**Description:** Variables d'environnement pour configuration fine.

**Exemples:**
- `OPENCODE_DISABLE_AUTOCOMPACT` - Désactiver compaction auto
- `OPENCODE_DISABLE_CLAUDE_CODE` - Désactiver lecture `.claude`
- `OPENCODE_ENABLE_EXA` - Activer Exa web search
- `OPENCODE_EXPERIMENTAL_LSP_TOOL` - Activer LSP tool expérimental

**Statut Cortex-CLI:** ⚠️ Partiel

---

### 26.4 OpenAI Codex - Fonctionnalités Additionnelles (Session 5)

#### 26.4.1 Network Sandbox Proxy avec Policy Enforcement 🔴 CRITIQUE

**Description:** Proxy réseau avec enforcement de politiques de sécurité (v0.90.0).

**Fonctionnalités:**
- Contrôle des accès réseau sortants
- Enforcement de politiques granulaires
- Protection SSRF intégrée

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 26.4.2 Connectors Support via App Server 🟠 IMPORTANT

**Description:** Support des connecteurs ChatGPT via app server et MCP (v0.90.0).

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 26.4.3 Collaboration Mode (Beta) 🔴 CRITIQUE

**Description:** Mode collaboration avec plan → execute handoff (v0.90.0).

**Modes:**
- **Coding** - Mode par défaut pour développement
- **Plan** - Mode planification avant exécution

**Fonctionnalités:**
- Prompt pour implémenter le plan et switch vers Execute
- Simplified mode selection
- Explorer role avec max-depth guardrails

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 26.4.4 Ephemeral Threads 🟡 UTILE

**Description:** Threads éphémères avec provenance metadata pour spawned threads (v0.90.0).

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 26.4.5 Thread Filtering et Unarchive 🟡 UTILE

**Description:** Filtrage sur thread list et restoration de threads archivés (v0.92.0).

**Nouvelles opérations:**
- `thread/unarchive` - Restaurer archived rollouts
- Thread list filtering pour large sets

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 26.4.6 Dynamic Tools Injection at Startup 🟠 IMPORTANT

**Description:** Injection d'outils dynamiques au démarrage via API v2 threads (v0.92.0).

**Fonctionnalité:** Route tool calls/responses end-to-end à travers server et core pipeline.

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 26.4.7 Multi-Agent Collaboration Enhancements 🔴 CRITIQUE

**Description:** Améliorations de la collaboration multi-agents (v0.92.0).

**Fonctionnalités:**
- Explorer role pour collaboration
- Better collab event mapping
- Max-depth guardrails
- Cap à 6 subagents maximum (v0.91.0)

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 26.4.8 Cached Web Search par Défaut 🟡 UTILE

**Description:** `web_search` cached est maintenant le comportement client par défaut (v0.92.0).

**Avantage:** Réduction des coûts et latence pour recherches répétées.

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 26.4.9 MCP Server OAuth Scopes in Config 🟡 UTILE

**Description:** Définir les scopes OAuth dans config.toml pour serveurs MCP (v0.92.0).

**Avantage:** Évite de passer `--scopes` à chaque login.

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 26.4.10 /permissions Command Simplifiée 🟡 UTILE

**Description:** Nouvelle commande `/permissions` avec set d'approbation réduit (v0.89.0).

**Note:** `/approvals` conservé pour compatibilité.

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 26.4.11 /skill UI pour Enable/Disable 🟡 UTILE

**Description:** Interface UI pour activer/désactiver des skills individuelles (v0.89.0).

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 26.4.12 Team Config pour Configuration Partagée 🟠 IMPORTANT

**Description:** Configuration d'équipe standardisée (Jan 2026).

**Fichiers partagés:**
- `config.toml` defaults
- `rules/` pour commandes hors sandbox
- `skills/` pour workflows réutilisables

**Hiérarchie de chargement:**
- `.codex/` dans cwd, parents, repo root
- User (`~/.codex/`)
- System (`/etc/codex/`)

**Statut Cortex-CLI:** ⚠️ Partiel

---

---

## 27. Tableau Comparatif Mis à Jour (Session 5)

### 27.1 Nouvelles Fonctionnalités Découvertes (Session 5)

| Fonctionnalité | Claude Code | Droid | OpenCode | Codex | Cortex-CLI |
|----------------|:-----------:|:-----:|:--------:|:-----:|:----------:|
| **TeammateTool/Swarms** | ✅ (hidden) | ❌ | ❌ | ❌ | ❌ |
| **Task DAG System** | ✅ | ❌ | ❌ | ❌ | ❌ |
| **Async Agent Messaging** | ✅ | ❌ | ❌ | ❌ | ❌ |
| **MCP Tool Search Auto** | ✅ | ❌ | ❌ | ❌ | ❌ |
| **Plugin SHA Pinning** | ✅ | ❌ | ❌ | ❌ | ❌ |
| **Setup Hook Event** | ✅ | ❌ | ❌ | ❌ | ❌ |
| **Analytics Admin API** | ✅ | ❌ | ❌ | ❌ | ❌ |
| **/share avec Clipboard** | ❌ | ✅ | ❌ | ❌ | ❌ |
| **/create-skill Guided** | ❌ | ✅ | ❌ | ❌ | ❌ |
| **Batched Permissions** | ❌ | ✅ | ❌ | ❌ | ❌ |
| **Multi-Option Spec Mode** | ❌ | ✅ | ❌ | ❌ | ❌ |
| **Hooks Auto-Migration** | ❌ | ✅ | ❌ | ❌ | ❌ |
| **Agent Attach Backend** | ❌ | ❌ | ✅ | ❌ | ⚠️ |
| **GitHub Agent Install** | ❌ | ❌ | ✅ | ❌ | ⚠️ |
| **Session Export/Import** | ❌ | ❌ | ✅ | ❌ | ❌ |
| **Network Sandbox Proxy** | ❌ | ❌ | ❌ | ✅ | ❌ |
| **Collaboration Mode** | ❌ | ❌ | ❌ | ✅ | ❌ |
| **Dynamic Tools Injection** | ❌ | ❌ | ❌ | ✅ | ❌ |
| **Multi-Agent Collab** | ✅ | ❌ | ❌ | ✅ | ❌ |
| **Team Config Sharing** | ❌ | ❌ | ❌ | ✅ | ⚠️ |

---

## 28. Nouvelles Priorisations (Session 5)

### 🔴 Priorité 1 Additionnelle (Session 5)

| Fonctionnalité | Source | Effort | Impact |
|----------------|--------|--------|--------|
| TeammateTool/Swarms | Claude Code | Très élevé | Très élevé |
| Task DAG System | Claude Code | Élevé | Très élevé |
| Async Agent Messaging | Claude Code | Élevé | Élevé |
| Network Sandbox Proxy | Codex | Élevé | Élevé |
| Collaboration Mode | Codex | Moyen | Élevé |
| Multi-Agent Collab | Claude Code, Codex | Élevé | Très élevé |
| GitHub Agent | OpenCode | Moyen | Élevé |

### 🟠 Priorité 2 Additionnelle (Session 5)

| Fonctionnalité | Source | Effort | Impact |
|----------------|--------|--------|--------|
| MCP Tool Search Auto | Claude Code | Moyen | Moyen |
| Plugin SHA Pinning | Claude Code | Bas | Moyen |
| Setup Hook Event | Claude Code | Bas | Moyen |
| Analytics Admin API | Claude Code | Moyen | Moyen |
| /create-skill Guided | Droid | Moyen | Moyen |
| Batched Permissions | Droid | Bas | Moyen |
| Multi-Option Spec Mode | Droid | Moyen | Moyen |
| Hooks Auto-Migration | Droid | Moyen | Moyen |
| Agent Attach Backend | OpenCode | Moyen | Moyen |
| Dynamic Tools Injection | Codex | Moyen | Moyen |
| Team Config Sharing | Codex | Bas | Moyen |
| PreToolUse additionalContext | Claude Code | Bas | Moyen |

### 🟡 Priorité 3 Additionnelle (Session 5)

| Fonctionnalité | Source | Effort | Impact |
|----------------|--------|--------|--------|
| History-Based Autocomplete | Claude Code | Bas | Bas |
| Cowork GUI | Claude Code | Élevé | Bas |
| Remote Session Browse | Claude Code | Moyen | Bas |
| PlansDirectory Setting | Claude Code | Bas | Bas |
| Permission Feedback | Claude Code | Bas | Bas |
| /rename Auto-Generated | Droid | Bas | Bas |
| /statusline PS1 Import | Droid | Bas | Bas |
| /wrapped Stats | Droid | Moyen | Bas |
| Settings Hot-Watch | Droid | Bas | Bas |
| @ Suggestions Folders | Droid | Bas | Bas |
| Session Export/Import | OpenCode | Bas | Bas |
| Web Interface mDNS | OpenCode | Moyen | Bas |
| Ephemeral Threads | Codex | Bas | Bas |
| Thread Filtering | Codex | Bas | Bas |
| Cached Web Search | Codex | Bas | Bas |
| MCP OAuth Scopes Config | Codex | Bas | Bas |
| /permissions Simplified | Codex | Bas | Bas |
| /skill Enable/Disable UI | Codex | Bas | Bas |

---

## 29. Résumé des Gaps Critiques (Session 5)

### Fonctionnalités Manquantes les Plus Importantes (Session 5)

1. **TeammateTool/Swarms** - Orchestration multi-agents avec teams, leaders et swarms
2. **Task DAG System** - Gestion de tâches avec graphe de dépendances et persistance
3. **Async Agent Messaging** - Communication asynchrone entre agents parallèles
4. **Network Sandbox Proxy** - Proxy réseau avec enforcement de politiques
5. **Collaboration Mode** - Mode collaboratif avec plan → execute workflow
6. **Multi-Agent Collaboration** - Coordination avancée avec explorer roles et guardrails

### Patterns Émergents (Session 5)

1. **Multi-Agent Orchestration Native** - Claude Code a un système de swarms complet (feature-flagged), Codex améliore constamment sa collaboration multi-agents
2. **Task Management Avancé** - DAG-based task systems deviennent la norme
3. **Security-First Sandboxing** - Codex continue d'investir dans le network proxy et l'isolation
4. **Auto-Migration Tools** - Droid facilite la migration depuis Claude Code
5. **Async-First Architecture** - Les communications agent deviennent asynchrones

### Recommandations Immédiates (Session 5)

1. **Multi-Agent:** Concevoir une architecture de swarms/teams pour cortex-agents
2. **Task System:** Implémenter un task manager avec DAG et persistance
3. **Network Security:** Développer un network sandbox proxy
4. **Collaboration:** Ajouter un mode plan → execute workflow
5. **Migration:** Créer des outils d'import depuis Claude Code et Droid
6. **MCP Enhancements:** Ajouter tool search auto mode et OAuth scopes config

---

## 30. Statistiques Comparatives Globales Mises à Jour (Session 5)

### 30.1 Fonctionnalités par Concurrent (Session 5)

| Concurrent | Fonctionnalités Uniques | Total Features |
|------------|------------------------|----------------|
| Claude Code | 28 | 70+ |
| Droid | 32 | 75+ |
| OpenCode | 20 | 55+ |
| Codex | 26 | 65+ |
| **Cortex-CLI** | **0** | **25-30** |

### 30.2 Gaps par Catégorie (Session 5)

| Catégorie | Gaps Critiques | Gaps Importants | Gaps Utiles |
|-----------|----------------|-----------------|-------------|
| Multi-Agent/Swarms | 9 | 12 | 8 |
| Sécurité/Sandbox | 6 | 5 | 4 |
| UX/TUI | 4 | 10 | 18 |
| Intégrations | 8 | 9 | 10 |
| Configuration | 4 | 8 | 12 |
| Task Management | 3 | 5 | 6 |

### 30.3 Effort Estimé Total (Session 5)

| Priorité | Nombre de Features | Effort Total Estimé |
|----------|-------------------|---------------------|
| 🔴 Critique | 30 | 12-15 mois développeur |
| 🟠 Important | 44 | 8-10 mois développeur |
| 🟡 Utile | 65+ | 5-7 mois développeur |

---

*Mise à jour effectuée le 2026-01-27 (Session 5)*
*Sources consultées: blakecrosley.com, docs.factory.ai, opencode.ai, developers.openai.com/codex, GitHub releases, Hacker News, Medium, YouTube*

---

## 31. Nouvelles Découvertes - Mise à jour 2026-01-27 (Session 6)

Cette section contient les fonctionnalités supplémentaires découvertes lors de l'analyse approfondie des concurrents (sixième session d'analyse).

### 31.1 Claude Code - Fonctionnalités Additionnelles (Session 6)

#### 31.1.1 Task Delete via TaskUpdate Tool 🟡 UTILE

**Description:** Possibilité de supprimer des tâches via l'outil TaskUpdate (v2.1.20).

**Fonctionnement:**
- L'utilisateur peut supprimer des tâches spécifiques du système de gestion
- Améliore la flexibilité du task management

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 31.1.2 PR Review Status Indicator avec Couleurs 🟡 UTILE

**Description:** Indicateur coloré du statut de review PR dans le footer du prompt (v2.1.20).

**États affichés:**
- Approved (vert)
- Changes requested (rouge)
- Pending review (jaune)
- Draft (gris)

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 31.1.3 Support --add-dir pour CLAUDE.md 🟠 IMPORTANT

**Description:** Charger des fichiers CLAUDE.md depuis des répertoires additionnels via le flag --add-dir (v2.1.20).

**Usage:**
```bash
claude --add-dir ../shared-rules --add-dir ../team-config
```

**Avantage:** Partage de règles entre projets sans duplication.

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 31.1.4 Skills avec Isolated Context et Hot Reloading 🔴 CRITIQUE

**Description:** Skills avec contexte isolé et rechargement en temps réel (v2.2).

**Fonctionnalités:**
- Isolation de contexte pour chaque skill
- Hot reloading sans redémarrage
- Modèles spécifiques par skill
- Allowed skills et hooks pour subagents

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 31.1.5 Wildcard Pattern Matching pour Skills 🟠 IMPORTANT

**Description:** Support des patterns wildcard pour les configurations de skills (v2.2).

**Exemple:**
```json
{
  "skills": {
    "mcp_*": "allow",
    "edit_*": "prompt"
  }
}
```

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 31.1.6 Real-Time Thinking Block 🟠 IMPORTANT

**Description:** Bloc de raisonnement en temps réel pendant l'exécution (v2.2).

**Fonctionnalités:**
- Affichage du processus de réflexion
- Décisions dynamiques visibles
- Meilleure transparence sur le raisonnement

**Statut Cortex-CLI:** ⚠️ Partiel (affichage thinking mais pas real-time blocks)

---

#### 31.1.7 Bash Subagent Integration 🟠 IMPORTANT

**Description:** Intégration améliorée des subagents bash (v2.2).

**Capacités:**
- Exécution de commandes bash dans un contexte isolé
- Préservation de l'état entre appels
- Meilleure gestion des erreurs

**Statut Cortex-CLI:** ⚠️ Partiel

---

#### 31.1.8 Tab Navigation Shortcuts Améliorés 🟡 UTILE

**Description:** Raccourcis de navigation Tab améliorés pour basculer entre modes (v2.2).

**Statut Cortex-CLI:** ❌ Non implémenté

---

### 31.2 Droid (Factory.ai) - Fonctionnalités Additionnelles (Session 6)

#### 31.2.1 CLI Axiom Skill 🟠 IMPORTANT

**Description:** Nouvelle skill pour interroger les métriques et logs CLI avec des datasets pertinents (v0.49.0).

**Fonctionnalités:**
- Query de métriques d'utilisation CLI
- Accès aux logs structurés
- Datasets et champs pertinents

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 31.2.2 Custom Models dans Model Selector 🟡 UTILE

**Description:** Les modèles personnalisés apparaissent maintenant dans le sélecteur de modèles (v0.49.0).

**Avantage:** Meilleure découvrabilité des modèles BYOK.

**Statut Cortex-CLI:** ⚠️ Partiel

---

#### 31.2.3 PR Overview dans FetchUrl 🟠 IMPORTANT

**Description:** Les résultats de fetch GitHub PR incluent maintenant une vue d'ensemble (v0.46.0).

**Informations incluses:**
- Fichiers modifiés
- Nombre de commentaires
- Table des matières

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 31.2.4 Background Processes Support Complet 🔴 CRITIQUE

**Description:** Support complet pour la gestion des processus en arrière-plan (v0.26.8).

**Commande:** `/bg-process`

**Fonctionnalités:**
- Lister les processus
- Tuer des processus
- Nettoyer les processus
- État persistant des processus

**Statut Cortex-CLI:** ⚠️ Partiel

---

#### 31.2.5 Directory-Specific Sessions 🟠 IMPORTANT

**Description:** Sessions stockées par répertoire avec changement automatique de répertoire (v0.26.7).

**Fonctionnalités:**
- Sessions automatiquement liées au répertoire de travail
- `/sessions` montre uniquement les sessions du répertoire courant + favorites
- Changement automatique de cwd lors du chargement

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 31.2.6 MCP Image Support 🟡 UTILE

**Description:** Les outils MCP peuvent retourner des images envoyées au LLM (v0.26.7).

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 31.2.7 MCP Registry avec 30+ Serveurs 🔴 CRITIQUE

**Description:** Expansion massive du registre MCP avec 30+ nouvelles intégrations (v0.26.10).

**Nouveaux serveurs:**
- **Développement:** Playwright, Braintrust, Honeycomb
- **Bases de données:** Supabase, MongoDB, Prisma, Neon
- **Sécurité:** Snyk, Semgrep
- **Et plus...**

**Statut Cortex-CLI:** ⚠️ Partiel via MCP client

---

#### 31.2.8 Interleaved Thinking Support 🟠 IMPORTANT

**Description:** Affichage de multiples blocs de pensée pendant le streaming (v0.27.4).

**Fonctionnalités:**
- Blocs de pensée entrelacés
- Blocs redactés avec messages de sécurité
- Setting on/off dans `/settings`

**Statut Cortex-CLI:** ⚠️ Partiel

---

#### 31.2.9 Project-Level MCP Configs 🟠 IMPORTANT

**Description:** Configuration MCP au niveau projet via `.factory/mcp.json` (v0.27.2).

**Avantage:** Configuration MCP partageable avec l'équipe.

**Statut Cortex-CLI:** ⚠️ Partiel

---

#### 31.2.10 /ide Command 🟡 UTILE

**Description:** Commande pour gérer les intégrations IDE (VS Code, Cursor, Windsurf) (v0.27.2).

**Fonctionnalités:**
- Affiche la version de l'extension actuelle
- Propose d'installer si absente

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 31.2.11 Extra Args dans Custom Models 🟡 UTILE

**Description:** Passer des arguments supplémentaires aux configurations de modèles personnalisés (v0.27.2).

**Arguments supportés:**
- `service_tier`
- `temperature`
- `top_p`
- Et autres...

**Statut Cortex-CLI:** ⚠️ Partiel

---

### 31.3 OpenCode - Fonctionnalités Additionnelles (Session 6)

#### 31.3.1 OpenCode Web Interface 🟠 IMPORTANT

**Description:** Interface web avec découverte mDNS et accès distant.

**Commande:**
```bash
opencode web --mdns --port 4096
```

**Fonctionnalités:**
- Interface web complète
- Découverte automatique via mDNS
- Accès mobile/tablette

**Statut Cortex-CLI:** ⚠️ Partiel via `cortex serve`

---

#### 31.3.2 GitHub Agent avec Installation Auto 🔴 CRITIQUE

**Description:** Agent GitHub pour automatisation des repositories avec installation facile.

**Commandes:**
```bash
opencode github install  # Installe l'agent dans le repo
opencode github run      # Exécute l'agent (via GitHub Actions)
```

**Fonctionnalités:**
- Configuration automatique du workflow
- Gestion des tokens
- Event mocking pour tests

**Statut Cortex-CLI:** ⚠️ Partiel

---

#### 31.3.3 MCP OAuth Management Complet 🟡 UTILE

**Description:** Gestion OAuth complète pour serveurs MCP.

**Commandes:**
```bash
opencode mcp auth [name]      # Authentifier
opencode mcp auth list        # Lister serveurs OAuth
opencode mcp logout [name]    # Supprimer credentials
opencode mcp debug <name>     # Debug OAuth
```

**Statut Cortex-CLI:** ⚠️ Partiel

---

#### 31.3.4 Stats Command avec Filtering 🟡 UTILE

**Description:** Statistiques d'utilisation détaillées avec options de filtrage.

**Options:**
```bash
opencode stats --days 30     # Derniers 30 jours
opencode stats --tools 10    # Top 10 outils
opencode stats --models      # Par modèle
opencode stats --project     # Par projet
```

**Statut Cortex-CLI:** ⚠️ Partiel via `/cost`

---

#### 31.3.5 Environment Variables Extensives 🟡 UTILE

**Description:** Variables d'environnement pour configuration fine.

**Variables clés:**
- `OPENCODE_DISABLE_AUTOCOMPACT` - Désactiver compaction auto
- `OPENCODE_DISABLE_CLAUDE_CODE` - Désactiver lecture `.claude`
- `OPENCODE_ENABLE_EXA` - Activer Exa web search
- `OPENCODE_EXPERIMENTAL_LSP_TOOL` - Activer LSP expérimental

**Statut Cortex-CLI:** ⚠️ Partiel

---

### 31.4 OpenAI Codex - Fonctionnalités Additionnelles (Session 6)

#### 31.4.1 /personality Command 🟡 UTILE

**Description:** Commande pour configurer la personnalité de l'agent (v0.92.0).

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 31.4.2 Dynamic Tools Injection via API v2 🔴 CRITIQUE

**Description:** Injection d'outils dynamiques au démarrage via threads API v2 (v0.92.0).

**Fonctionnalités:**
- Route les appels/réponses d'outils end-to-end
- Pipeline serveur et core intégré
- Flexibilité maximale pour outils custom

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 31.4.3 Thread Filtering et Unarchive 🟡 UTILE

**Description:** Filtrage sur liste de threads et restauration de threads archivés (v0.92.0).

**Nouvelles opérations:**
- `thread/unarchive` - Restaurer rollouts archivés
- Filtrage pour grands ensembles de threads

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 31.4.4 MCP OAuth Scopes dans Config 🟡 UTILE

**Description:** Définir les scopes OAuth dans config.toml pour serveurs MCP (v0.92.0).

**Avantage:** Évite de passer `--scopes` à chaque login.

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 31.4.5 Multi-Agent Collaboration Améliorée 🔴 CRITIQUE

**Description:** Améliorations majeures de la collaboration multi-agents (v0.92.0).

**Fonctionnalités:**
- **Explorer role** pour collaboration
- Meilleur mapping des événements collab
- **Max-depth guardrails** pour éviter l'explosion
- Cap à 6 subagents maximum (v0.91.0)

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 31.4.6 Cached Web Search par Défaut 🟡 UTILE

**Description:** `web_search` cached est maintenant le comportement par défaut (v0.92.0).

**Avantages:**
- Réduction des coûts
- Latence réduite pour recherches répétées

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 31.4.7 Network Sandbox Proxy 🔴 CRITIQUE

**Description:** Proxy réseau avec enforcement de politiques de sécurité (v0.90.0).

**Fonctionnalités:**
- Contrôle des accès réseau sortants
- Enforcement granulaire de politiques
- Protection SSRF intégrée

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 31.4.8 Collaboration Mode Beta (Plan → Execute) 🔴 CRITIQUE

**Description:** Mode collaboration avec workflow plan → execute (v0.90.0).

**Modes:**
- **Coding** - Mode par défaut
- **Plan** - Planification avant exécution

**Workflow:**
1. User décrit la tâche
2. Agent planifie en mode Plan
3. Prompt pour implémenter et switch vers Execute
4. Exécution avec les modifications

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 31.4.9 Connectors Support via App Server 🟠 IMPORTANT

**Description:** Support des connecteurs ChatGPT via app server et MCP (v0.90.0).

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 31.4.10 Ephemeral Threads avec Provenance 🟡 UTILE

**Description:** Threads éphémères avec metadata de provenance pour spawned threads (v0.90.0).

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 31.4.11 /permissions Command Simplifiée 🟡 UTILE

**Description:** Nouvelle commande `/permissions` avec set d'approbation réduit (v0.89.0).

**Note:** `/approvals` conservé pour compatibilité.

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 31.4.12 /skill UI Enable/Disable 🟡 UTILE

**Description:** Interface UI pour activer/désactiver des skills individuelles (v0.89.0).

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 31.4.13 Team Config pour Configuration Partagée 🔴 CRITIQUE

**Description:** Configuration d'équipe standardisée pour Codex.

**Fichiers partagés:**
- `config.toml` defaults
- `rules/` pour commandes hors sandbox
- `skills/` pour workflows réutilisables

**Hiérarchie de chargement:**
1. `.codex/` dans cwd, parents, repo root
2. User (`~/.codex/`)
3. System (`/etc/codex/`)

**Override:** `requirements.toml` pour contraintes admin.

**Statut Cortex-CLI:** ⚠️ Partiel

---

#### 31.4.14 Slack Integration Native 🔴 CRITIQUE

**Description:** Intégration Slack native pour Codex (GA).

**Fonctionnalités:**
- Interagir avec Codex dans les channels Slack
- Délégation de tâches
- Réponses context-aware automatiques

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 31.4.15 Codex SDK TypeScript 🔴 CRITIQUE

**Description:** SDK pour intégrer Codex dans des applications custom.

**Exemple:**
```typescript
import { Codex } from "@openai/codex-sdk";

const agent = new Codex();
const thread = await agent.startThread();
const result = await thread.run("Explore this repo");
```

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 31.4.16 Admin Analytics Dashboard 🟠 IMPORTANT

**Description:** Dashboards analytics pour les admins d'espace de travail.

**Métriques:**
- Usage de Codex
- Feedback de code review
- Statistiques par équipe

**Statut Cortex-CLI:** ❌ Non implémenté

---

---

## 32. Tableau Comparatif Mis à Jour (Session 6)

### 32.1 Nouvelles Fonctionnalités Découvertes (Session 6)

| Fonctionnalité | Claude Code | Droid | OpenCode | Codex | Cortex-CLI |
|----------------|:-----------:|:-----:|:--------:|:-----:|:----------:|
| **Skills Hot Reloading** | ✅ | ❌ | ❌ | ❌ | ❌ |
| **Wildcard Patterns Skills** | ✅ | ❌ | ❌ | ❌ | ❌ |
| **Real-Time Thinking Block** | ✅ | ❌ | ❌ | ❌ | ⚠️ |
| **--add-dir CLAUDE.md** | ✅ | ❌ | ❌ | ❌ | ❌ |
| **CLI Axiom Skill** | ❌ | ✅ | ❌ | ❌ | ❌ |
| **PR Overview FetchUrl** | ❌ | ✅ | ❌ | ❌ | ❌ |
| **Background Processes /bg-process** | ❌ | ✅ | ❌ | ❌ | ⚠️ |
| **Directory-Specific Sessions** | ❌ | ✅ | ❌ | ❌ | ❌ |
| **MCP Registry 30+ Servers** | ❌ | ✅ | ❌ | ❌ | ⚠️ |
| **Interleaved Thinking** | ❌ | ✅ | ❌ | ❌ | ⚠️ |
| **GitHub Agent Install** | ❌ | ❌ | ✅ | ❌ | ⚠️ |
| **Web Interface mDNS** | ❌ | ❌ | ✅ | ❌ | ⚠️ |
| **/personality Command** | ❌ | ❌ | ❌ | ✅ | ❌ |
| **Dynamic Tools Injection** | ❌ | ❌ | ❌ | ✅ | ❌ |
| **Network Sandbox Proxy** | ❌ | ❌ | ❌ | ✅ | ❌ |
| **Collaboration Mode Beta** | ❌ | ❌ | ❌ | ✅ | ❌ |
| **Slack Integration Native** | ❌ | ❌ | ❌ | ✅ | ❌ |
| **Codex SDK TypeScript** | ❌ | ❌ | ❌ | ✅ | ❌ |
| **Team Config Sharing** | ❌ | ❌ | ❌ | ✅ | ⚠️ |
| **Admin Analytics Dashboard** | ✅ | ❌ | ❌ | ✅ | ❌ |

---

## 33. Nouvelles Priorisations (Session 6)

### 🔴 Priorité 1 Additionnelle (Session 6)

| Fonctionnalité | Source | Effort | Impact |
|----------------|--------|--------|--------|
| Skills Hot Reloading | Claude Code | Moyen | Élevé |
| Network Sandbox Proxy | Codex | Élevé | Très élevé |
| Collaboration Mode Beta | Codex | Moyen | Élevé |
| Slack Integration Native | Codex | Élevé | Élevé |
| Codex SDK TypeScript | Codex | Élevé | Élevé |
| MCP Registry 30+ Servers | Droid | Moyen | Élevé |
| Dynamic Tools Injection | Codex | Moyen | Élevé |
| Background Processes | Droid | Moyen | Élevé |
| Team Config Sharing | Codex | Moyen | Élevé |

### 🟠 Priorité 2 Additionnelle (Session 6)

| Fonctionnalité | Source | Effort | Impact |
|----------------|--------|--------|--------|
| --add-dir CLAUDE.md | Claude Code | Bas | Moyen |
| Wildcard Patterns Skills | Claude Code | Bas | Moyen |
| Real-Time Thinking Block | Claude Code | Moyen | Moyen |
| CLI Axiom Skill | Droid | Moyen | Moyen |
| PR Overview FetchUrl | Droid | Bas | Moyen |
| Directory-Specific Sessions | Droid | Moyen | Moyen |
| Interleaved Thinking | Droid | Moyen | Moyen |
| Project-Level MCP Configs | Droid | Bas | Moyen |
| GitHub Agent Install | OpenCode | Moyen | Moyen |
| Connectors Support | Codex | Moyen | Moyen |
| Admin Analytics | Claude Code, Codex | Moyen | Moyen |

### 🟡 Priorité 3 Additionnelle (Session 6)

| Fonctionnalité | Source | Effort | Impact |
|----------------|--------|--------|--------|
| Task Delete via TaskUpdate | Claude Code | Bas | Bas |
| PR Review Status Indicator | Claude Code | Bas | Bas |
| Tab Navigation Shortcuts | Claude Code | Bas | Bas |
| Custom Models Selector | Droid | Bas | Bas |
| MCP Image Support | Droid | Bas | Bas |
| /ide Command | Droid | Bas | Bas |
| Extra Args Custom Models | Droid | Bas | Bas |
| Web Interface mDNS | OpenCode | Moyen | Bas |
| MCP OAuth Management | OpenCode | Bas | Bas |
| Stats Command Filtering | OpenCode | Bas | Bas |
| /personality Command | Codex | Bas | Bas |
| Thread Filtering | Codex | Bas | Bas |
| MCP OAuth Scopes Config | Codex | Bas | Bas |
| Cached Web Search | Codex | Bas | Bas |
| /permissions Simplifiée | Codex | Bas | Bas |
| /skill Enable/Disable UI | Codex | Bas | Bas |
| Ephemeral Threads | Codex | Bas | Bas |

---

## 34. Résumé des Gaps Critiques (Session 6)

### Fonctionnalités Manquantes les Plus Importantes (Session 6)

1. **Network Sandbox Proxy** - Contrôle sécurisé des accès réseau sortants avec policies
2. **Collaboration Mode (Plan → Execute)** - Workflow structuré planification puis exécution
3. **Slack Integration Native** - Délégation de tâches directement depuis Slack
4. **Codex SDK TypeScript** - SDK pour intégrer Codex dans des applications custom
5. **Skills Hot Reloading** - Rechargement en temps réel des skills sans redémarrage
6. **Dynamic Tools Injection** - Injection d'outils au runtime via API
7. **Team Config Sharing** - Configuration d'équipe partagée et standardisée
8. **MCP Registry 30+ Servers** - Large bibliothèque de serveurs MCP pré-configurés

### Patterns Émergents (Session 6)

1. **Security-First Sandboxing** - Codex continue d'investir massivement dans le network proxy et l'isolation
2. **Enterprise Integrations** - Slack et autres intégrations enterprise deviennent critiques
3. **SDK Strategy** - Codex SDK permet l'intégration dans n'importe quel workflow
4. **Real-Time Features** - Hot reloading, thinking blocks en temps réel
5. **Team Configuration** - Standardisation des configs d'équipe pour l'enterprise
6. **MCP Ecosystem** - Expansion rapide du catalogue de serveurs MCP

### Recommandations Immédiates (Session 6)

1. **Sécurité:** Implémenter un network sandbox proxy avec policies configurables
2. **Enterprise:** Ajouter une intégration Slack native
3. **SDK:** Créer un SDK TypeScript/Rust pour intégration programmatique
4. **Skills:** Implémenter le hot reloading pour les skills
5. **MCP:** Étendre le registre MCP avec plus de serveurs pré-configurés
6. **Collaboration:** Ajouter un mode Plan → Execute pour les workflows structurés
7. **Team Config:** Implémenter la configuration d'équipe partagée

---

## 35. Statistiques Comparatives Globales Mises à Jour (Session 6)

### 35.1 Fonctionnalités par Concurrent (Session 6)

| Concurrent | Fonctionnalités Uniques | Total Features |
|------------|------------------------|----------------|
| Claude Code | 32 | 80+ |
| Droid | 38 | 85+ |
| OpenCode | 24 | 60+ |
| Codex | 34 | 75+ |
| **Cortex-CLI** | **0** | **25-30** |

### 35.2 Gaps par Catégorie (Session 6)

| Catégorie | Gaps Critiques | Gaps Importants | Gaps Utiles |
|-----------|----------------|-----------------|-------------|
| Multi-Agent/Swarms | 10 | 14 | 10 |
| Sécurité/Sandbox | 7 | 6 | 5 |
| UX/TUI | 5 | 12 | 22 |
| Intégrations | 10 | 11 | 12 |
| Configuration | 5 | 10 | 14 |
| Task Management | 4 | 6 | 8 |
| Enterprise/SDK | 4 | 4 | 4 |

### 35.3 Effort Estimé Total (Session 6)

| Priorité | Nombre de Features | Effort Total Estimé |
|----------|-------------------|---------------------|
| 🔴 Critique | 39 | 15-18 mois développeur |
| 🟠 Important | 55 | 10-12 mois développeur |
| 🟡 Utile | 82+ | 6-8 mois développeur |

---

*Mise à jour effectuée le 2026-01-27 (Session 6)*
*Sources consultées: claudelog.com, docs.factory.ai, opencode.ai, developers.openai.com/codex, GitHub releases, Hacker News, Medium, YouTube*

---

## 36. Nouvelles Découvertes - Mise à jour 2026-01-27 (Session 7)

Cette section contient les fonctionnalités supplémentaires découvertes lors de l'analyse approfondie des concurrents (septième session d'analyse).

### 36.1 Claude Code - Fonctionnalités Additionnelles (Session 7)

#### 36.1.1 JSON-RPC Streaming Input Format 🟠 IMPORTANT

**Description:** Support du format stream-json pour les entrées multi-turn en mode non-interactif.

**Usage:**
```bash
claude -p --output-format json --input-format stream-json
```

**Avantages:**
- Permet des conversations programmatiques multi-turn
- Intégration plus facile avec des pipelines CI/CD
- Support de sessions continues via stdin

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 36.1.2 Setting Sources Control 🟡 UTILE

**Description:** Contrôle granulaire des sources de configuration à charger.

```bash
claude --setting-sources user,project
# Ignore les settings locaux
```

**Sources disponibles:** `user`, `project`, `local`

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 36.1.3 Permission Mode Flag 🟠 IMPORTANT

**Description:** Démarrer directement dans un mode de permission spécifique.

```bash
claude --permission-mode plan
```

**Modes disponibles:**
- `plan` - Mode planification (lecture seule)
- `default` - Mode normal avec confirmations
- `bypass` - Mode sans confirmations (dangereux)

**Statut Cortex-CLI:** ⚠️ Partiel via `cortex-execpolicy`

---

#### 36.1.4 Strict MCP Config Flag 🟡 UTILE

**Description:** Utiliser uniquement les serveurs MCP du fichier config spécifié, ignorer les autres.

```bash
claude --strict-mcp-config --mcp-config ./mcp.json
```

**Usage:** Environnements contrôlés où seuls certains serveurs MCP sont autorisés.

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 36.1.5 Verbose Logging Mode 🟡 UTILE

**Description:** Mode de logging verbeux avec sortie turn-by-turn complète.

```bash
claude --verbose
```

**Avantage:** Utile pour le debugging en mode print et interactif.

**Statut Cortex-CLI:** ⚠️ Partiel

---

#### 36.1.6 No Session Persistence Flag 🟡 UTILE

**Description:** Désactiver la persistence des sessions sur disque.

```bash
claude -p --no-session-persistence "query"
```

**Usage:** Sessions éphémères, CI/CD, environnements sensibles.

**Statut Cortex-CLI:** ❌ Non implémenté

---

### 36.2 Droid (Factory.ai) - Fonctionnalités Additionnelles (Session 7)

#### 36.2.1 Stream Output Formats Avancés 🔴 CRITIQUE

**Description:** Multiples formats de sortie pour intégration et automation.

**Formats supportés:**
| Format | Description |
|--------|-------------|
| `text` | Texte brut (défaut) |
| `json` | JSON structuré |
| `stream-json` | JSON streamé ligne par ligne |
| `stream-jsonrpc` | JSON-RPC pour conversations multi-turn |

```bash
droid exec -o stream-jsonrpc --input-format stream-jsonrpc
```

**Statut Cortex-CLI:** ⚠️ Partiel (json et text supportés, pas stream-jsonrpc)

---

#### 36.2.2 Delegation URL pour Slack/Linear 🟠 IMPORTANT

**Description:** Déléguer des sessions à des threads Slack ou issues Linear.

```bash
droid exec --delegation-url <slack-thread-url> "task"
droid exec --delegation-url <linear-issue-url> "task"
```

**Fonctionnalités:**
- Réponses automatiques dans le thread/issue
- Updates de progrès en temps réel
- Intégration bidirectionnelle

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 36.2.3 Spec Model Override 🟠 IMPORTANT

**Description:** Utiliser un modèle différent pour le mode spécification.

```bash
droid exec --use-spec --spec-model claude-sonnet-4-5-20250929 --spec-reasoning-effort high
```

**Avantage:** Modèle plus puissant pour la phase de planification, modèle plus rapide pour l'exécution.

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 36.2.4 Reasoning Effort Levels 🟠 IMPORTANT

**Description:** Configuration des niveaux d'effort de raisonnement.

```bash
droid exec -r high "complex debugging task"
```

**Niveaux:** `off`, `none`, `low`, `medium`, `high`

**Statut Cortex-CLI:** ⚠️ Partiel

---

#### 36.2.5 ASCII Startup Animation 🟡 UTILE

**Description:** Animation du logo Droid au démarrage du CLI (configurable).

**Configuration:** Désactivable dans les settings.

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 36.2.6 Completion Sounds Configurables 🟡 UTILE

**Description:** Sons de notification configurables quand les commandes se terminent.

**Fonctionnalités:**
- Sons différents en mode focus
- Support de fichiers audio personnalisés
- Désactivable dans les settings

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 36.2.7 Ctrl+Z Suspend Support 🟡 UTILE

**Description:** Support de Ctrl+Z pour suspendre le TUI comme d'autres applications terminal.

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 36.2.8 Decoupled Modes and Autonomy 🟠 IMPORTANT

**Description:** Les modes (plan/build) et les niveaux d'autonomie sont maintenant des settings indépendants.

**Avantage:** Plus de flexibilité dans la configuration du comportement de l'agent.

**Statut Cortex-CLI:** ⚠️ Partiel

---

### 36.3 OpenCode - Fonctionnalités Additionnelles (Session 7)

#### 36.3.1 Zen Optimized Models 🔴 CRITIQUE

**Description:** Ensemble de modèles optimisés et validés spécifiquement pour les coding agents.

**Caractéristiques:**
- Modèles benchmarkés pour le coding
- Performance consistante et validée
- Pas besoin de tester chaque modèle

**Avantage:** Résultats fiables sans expérimentation.

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 36.3.2 LSP Auto-Loading 🔴 CRITIQUE

**Description:** Chargement automatique des LSPs appropriés pour le LLM selon le langage.

**Langages supportés:** 40+ langages avec détection automatique.

**Avantage:** Context awareness immédiat sans configuration.

**Statut Cortex-CLI:** ⚠️ Partiel via `cortex-lsp`

---

#### 36.3.3 GitHub Copilot Login 🔴 CRITIQUE

**Description:** Connexion avec compte GitHub pour utiliser Copilot directement.

**Avantages:**
- Utiliser l'abonnement Copilot existant
- Pas de risque de suspension de compte
- Reconnaissance officielle par GitHub

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 36.3.4 ChatGPT Plus/Pro Login 🟠 IMPORTANT

**Description:** Connexion avec compte OpenAI pour utiliser ChatGPT Plus ou Pro.

**Avantage:** Utiliser l'abonnement existant sans API key séparée.

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 36.3.5 Multi-Session Parallel 🟠 IMPORTANT

**Description:** Lancer plusieurs agents en parallèle sur le même projet.

**Fonctionnalités:**
- Sessions indépendantes
- Pas de conflit de contexte
- Travail simultané sur différentes tâches

**Statut Cortex-CLI:** ⚠️ Partiel (plusieurs instances possibles mais pas coordonnées)

---

#### 36.3.6 Share Links 🟡 UTILE

**Description:** Partager un lien vers n'importe quelle session pour référence ou debugging.

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 36.3.7 Desktop App Beta 🟡 UTILE

**Description:** Application desktop native disponible en beta sur macOS, Windows et Linux.

**Statut Cortex-CLI:** ⚠️ Partiel via `cortex-gui`

---

### 36.4 OpenAI Codex - Fonctionnalités Additionnelles (Session 7)

#### 36.4.1 Explorer Role pour Multi-Agent 🔴 CRITIQUE

**Description:** Rôle "Explorer" pour la collaboration multi-agents avec guardrails max-depth.

**Fonctionnalités:**
- Rôle spécialisé pour l'exploration
- Limitation de profondeur automatique
- Mapping amélioré des événements de collaboration

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 36.4.2 Thread/Unarchive RPC 🟡 UTILE

**Description:** Restaurer des rollouts archivés vers des sessions actives.

**Usage:** Récupérer des sessions archivées pour continuation.

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 36.4.3 User Message Metadata 🟡 UTILE

**Description:** Support amélioré des métadonnées de messages utilisateur.

**Fonctionnalités:**
- Annotations UI persistantes à travers les rebuilds d'historique
- Meilleure coordination pour multi-thread

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 36.4.4 User Shell Commands sous Snapshot 🟠 IMPORTANT

**Description:** Les commandes shell utilisateur s'exécutent sous le snapshot utilisateur.

**Avantage:** Les aliases et configurations shell sont respectés.

**Statut Cortex-CLI:** ⚠️ Partiel via `cortex-shell-snapshot`

---

#### 36.4.5 Improved Token Estimation 🟠 IMPORTANT

**Description:** Estimation de tokens améliorée et plus précise pendant la compaction.

**Avantage:** Meilleur budgeting pour les sessions longues.

**Statut Cortex-CLI:** ⚠️ Partiel

---

#### 36.4.6 SKILL.json Metadata Loading 🟡 UTILE

**Description:** Chargement des métadonnées d'interface depuis SKILL.json.

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 36.4.7 Request User Input Restrictions 🟡 UTILE

**Description:** `request_user_input` maintenant rejeté en dehors des modes Plan/Pair.

**Avantage:** Prévention des appels d'outils invalides.

**Statut Cortex-CLI:** ❌ Non implémenté

---

#### 36.4.8 GitHub Integration Améliorée 🟠 IMPORTANT

**Description:** Intégration GitHub pour code reviews et automation.

**Fonctionnalités:**
- Review automatisée via Codex
- Création de PRs
- Analyse de code sur push

**Statut Cortex-CLI:** ⚠️ Partiel via `cortex pr`

---

#### 36.4.9 Linear Integration 🟠 IMPORTANT

**Description:** Intégration native avec Linear pour la gestion de tickets.

**Fonctionnalités:**
- Suivi des issues
- Création automatique de branches
- Updates de statut

**Statut Cortex-CLI:** ❌ Non implémenté

---

---

## 37. Tableau Comparatif Mis à Jour (Session 7)

### 37.1 Nouvelles Fonctionnalités Découvertes (Session 7)

| Fonctionnalité | Claude Code | Droid | OpenCode | Codex | Cortex-CLI |
|----------------|:-----------:|:-----:|:--------:|:-----:|:----------:|
| **JSON-RPC Streaming Input** | ✅ | ✅ | ❌ | ❌ | ❌ |
| **Permission Mode Flag** | ✅ | ❌ | ❌ | ❌ | ⚠️ |
| **Strict MCP Config** | ✅ | ❌ | ❌ | ❌ | ❌ |
| **Delegation URL** | ❌ | ✅ | ❌ | ❌ | ❌ |
| **Spec Model Override** | ❌ | ✅ | ❌ | ❌ | ❌ |
| **Decoupled Modes/Autonomy** | ❌ | ✅ | ❌ | ❌ | ⚠️ |
| **Zen Optimized Models** | ❌ | ❌ | ✅ | ❌ | ❌ |
| **LSP Auto-Loading** | ❌ | ❌ | ✅ | ❌ | ⚠️ |
| **GitHub Copilot Login** | ❌ | ❌ | ✅ | ❌ | ❌ |
| **ChatGPT Plus/Pro Login** | ❌ | ❌ | ✅ | ❌ | ❌ |
| **Explorer Role Multi-Agent** | ❌ | ❌ | ❌ | ✅ | ❌ |
| **User Shell Snapshot** | ❌ | ❌ | ❌ | ✅ | ⚠️ |
| **Token Estimation Improved** | ❌ | ❌ | ❌ | ✅ | ⚠️ |
| **GitHub Integration** | ❌ | ❌ | ❌ | ✅ | ⚠️ |
| **Linear Integration** | ❌ | ✅ | ❌ | ✅ | ❌ |
| **Completion Sounds** | ❌ | ✅ | ❌ | ❌ | ❌ |

---

## 38. Nouvelles Priorisations (Session 7)

### 🔴 Priorité 1 Additionnelle (Session 7)

| Fonctionnalité | Source | Effort | Impact |
|----------------|--------|--------|--------|
| Stream Formats Avancés (JSON-RPC) | Claude Code, Droid | Moyen | Élevé |
| Zen Optimized Models | OpenCode | Bas | Élevé |
| LSP Auto-Loading | OpenCode | Moyen | Élevé |
| GitHub Copilot Login | OpenCode | Moyen | Élevé |
| Explorer Role Multi-Agent | Codex | Moyen | Élevé |

### 🟠 Priorité 2 Additionnelle (Session 7)

| Fonctionnalité | Source | Effort | Impact |
|----------------|--------|--------|--------|
| Permission Mode Flag | Claude Code | Bas | Moyen |
| Delegation URL | Droid | Moyen | Moyen |
| Spec Model Override | Droid | Bas | Moyen |
| Decoupled Modes/Autonomy | Droid | Moyen | Moyen |
| ChatGPT Plus/Pro Login | OpenCode | Moyen | Moyen |
| Multi-Session Parallel | OpenCode | Moyen | Moyen |
| User Shell Snapshot | Codex | Moyen | Moyen |
| Token Estimation Improved | Codex | Bas | Moyen |
| GitHub Integration Améliorée | Codex | Moyen | Moyen |
| Linear Integration | Droid, Codex | Moyen | Moyen |

### 🟡 Priorité 3 Additionnelle (Session 7)

| Fonctionnalité | Source | Effort | Impact |
|----------------|--------|--------|--------|
| Setting Sources Control | Claude Code | Bas | Bas |
| Strict MCP Config | Claude Code | Bas | Bas |
| Verbose Logging Mode | Claude Code | Bas | Bas |
| No Session Persistence | Claude Code | Bas | Bas |
| ASCII Startup Animation | Droid | Bas | Bas |
| Completion Sounds | Droid | Bas | Bas |
| Ctrl+Z Suspend Support | Droid | Bas | Bas |
| Share Links | OpenCode | Bas | Bas |
| Desktop App | OpenCode | Élevé | Bas |
| Thread/Unarchive RPC | Codex | Bas | Bas |
| User Message Metadata | Codex | Bas | Bas |
| SKILL.json Metadata | Codex | Bas | Bas |

---

## 39. Résumé des Gaps Critiques (Session 7)

### Fonctionnalités Manquantes les Plus Importantes (Session 7)

1. **Stream Formats Avancés** - Support JSON-RPC pour automation et conversations multi-turn
2. **Zen Optimized Models** - Modèles pré-validés pour coding agents
3. **LSP Auto-Loading** - Chargement automatique des LSPs par langage
4. **GitHub Copilot Login** - Support officiel de Copilot dans le terminal
5. **Explorer Role** - Rôle spécialisé pour multi-agent avec guardrails

### Patterns Émergents (Session 7)

1. **Model Provider Flexibility** - OpenCode permet de se connecter avec ses abonnements existants (Copilot, ChatGPT)
2. **Streaming Protocols** - JSON-RPC devient standard pour l'automation
3. **Pre-validated Models** - Les "Zen models" simplifient le choix de modèle
4. **Autonomy Decoupling** - Séparation modes et autonomie pour plus de flexibilité
5. **Linear/GitHub Deep Integration** - Intégrations natives pour gestion de projet

### Recommandations Immédiates (Session 7)

1. **Streaming:** Implémenter le format stream-jsonrpc pour automation avancée
2. **Models:** Créer un système de modèles validés/recommandés
3. **LSP:** Améliorer l'auto-loading des LSPs par langage
4. **Auth:** Explorer les partenariats pour login Copilot/ChatGPT
5. **Project Management:** Ajouter intégration Linear native

---

## 40. Statistiques Comparatives Globales Mises à Jour (Session 7)

### 40.1 Fonctionnalités par Concurrent (Session 7)

| Concurrent | Fonctionnalités Uniques | Total Features |
|------------|------------------------|----------------|
| Claude Code | 35 | 85+ |
| Droid | 42 | 90+ |
| OpenCode | 28 | 65+ |
| Codex | 38 | 80+ |
| **Cortex-CLI** | **0** | **25-30** |

### 40.2 Gaps par Catégorie (Session 7)

| Catégorie | Gaps Critiques | Gaps Importants | Gaps Utiles |
|-----------|----------------|-----------------|-------------|
| Multi-Agent/Swarms | 11 | 15 | 11 |
| Sécurité/Sandbox | 7 | 7 | 6 |
| UX/TUI | 6 | 14 | 26 |
| Intégrations | 12 | 13 | 14 |
| Configuration | 6 | 12 | 17 |
| Task Management | 4 | 7 | 9 |
| Enterprise/SDK | 5 | 5 | 5 |
| Streaming/Protocols | 2 | 3 | 2 |

### 40.3 Effort Estimé Total (Session 7)

| Priorité | Nombre de Features | Effort Total Estimé |
|----------|-------------------|---------------------|
| 🔴 Critique | 44 | 17-20 mois développeur |
| 🟠 Important | 65 | 12-15 mois développeur |
| 🟡 Utile | 94+ | 8-10 mois développeur |

---

## 41. Fonctionnalités Actuelles de Cortex-CLI (Mise à jour 2026-01-27)

Cette section résume les fonctionnalités déjà implémentées dans Cortex-CLI et les crates correspondants.

### 41.1 Fonctionnalités Implémentées ✅

| Catégorie | Fonctionnalité | Crate/Module |
|-----------|---------------|--------------|
| **Sécurité** | Network Proxy avec SSRF protection | `cortex-network-proxy` |
| **Sécurité** | Sandbox modes (Linux, macOS, Windows) | `cortex-sandbox`, `cortex-linux-sandbox`, `cortex-windows-sandbox` |
| **Shell** | Shell Snapshot System | `cortex-shell-snapshot` |
| **TUI** | Backtracking/Undo/Redo | `cortex-tui/backtrack.rs`, `/undo`, `/redo` |
| **TUI** | Session Fork | `/fork` |
| **TUI** | Session Rewind | `/rewind` |
| **TUI** | Favorite Sessions | `/favorite`, `/unfavorite` |
| **Session** | Session Sharing | `cortex-share` |
| **Session** | Session Export/Import | `cortex-cli/export_cmd.rs`, `import_cmd.rs` |
| **Agents** | Custom Agents | `cortex-agents`, `/agents` |
| **Commands** | Custom Slash Commands | `cortex-commands`, `/commands` |
| **Code** | Code Review | `cortex-review` |
| **Code** | LSP Integration | `cortex-lsp` |
| **Code** | Ghost/Checkpoint System | `cortex-ghost` |
| **Code** | Patch Application | `cortex-apply-patch` |
| **Hooks** | Hook System (multiple events) | `cortex-hooks` |
| **Hooks** | Prompt-based Hooks (LLM) | `cortex-hooks/prompt_hook.rs` |
| **MCP** | MCP Client | `cortex-mcp-client` |
| **MCP** | MCP Server | `cortex-mcp-server` |
| **Models** | Local Models (Ollama) | `cortex-ollama` |
| **Models** | LM Studio Support | `cortex-lmstudio` |
| **IDE** | ACP Server (Agent Client Protocol) | `cortex-cli/acp_cmd.rs` |
| **Server** | HTTP API Server | `cortex-app-server` |
| **Execution** | Exec Policy | `cortex-execpolicy` |
| **Execution** | Autonomy Levels | `cortex-engine/autonomy.rs` |
| **Utils** | Rate Limits Tracking | `cortex-ratelimits` |
| **Utils** | Compaction | `cortex-compact` |
| **Utils** | GitHub Integration | `cortex-cli/github_cmd.rs` |
| **Utils** | PR Checkout | `cortex-cli/pr_cmd.rs` |
| **Utils** | Web Scraping | `cortex-cli/scrape_cmd.rs` |
| **Utils** | Stats/Usage | `cortex-cli/stats_cmd.rs` |
| **Plugins** | Plugin System | `cortex-plugins` |
| **Feedback** | Feedback System | `cortex-feedback` |
| **GUI** | Desktop GUI | `cortex-gui` |

### 41.2 Commandes TUI Disponibles

Cortex-CLI dispose de plus de 50 commandes slash intégrées organisées par catégorie:

**Général:** `/help`, `/quit`, `/version`, `/upgrade`, `/settings`, `/reload-config`, `/copy`, `/theme`, `/compact`, `/palette`, `/init`, `/commands`, `/agents`, `/share`

**Auth:** `/login`, `/logout`, `/account`

**Billing:** `/billing`, `/usage`, `/refresh`

**Session:** `/session`, `/clear`, `/new`, `/resume`, `/sessions`, `/fork`, `/rename`, `/favorite`, `/unfavorite`, `/export`, `/timeline`, `/rewind`, `/undo`, `/redo`, `/delete`

**Navigation:** `/diff`, `/transcript`, `/history`, `/scroll`, `/goto`

**Files:** `/add`, `/remove`, `/search`, `/ls`, `/mention`, `/images`, `/tree`, `/context`

**Model:** `/model`, `/models`, `/approval`, `/sandbox`, `/auto`, `/temperature`, `/tokens`

**MCP:** `/mcp`

**Debug:** `/debug`, `/status`, `/config`, `/logs`, `/dump`, `/metrics`

### 41.3 Crates Principaux

| Crate | Description |
|-------|-------------|
| `cortex-cli` | Point d'entrée CLI principal |
| `cortex-tui` | Interface Terminal User |
| `cortex-engine` | Moteur d'exécution principal |
| `cortex-core` | Widgets et composants TUI de base |
| `cortex-protocol` | Types et protocoles partagés |
| `cortex-common` | Utilitaires communs |
| `cortex-storage` | Gestion du stockage de sessions |
| `cortex-resume` | Reprise de sessions |
| `cortex-agents` | Système d'agents |
| `cortex-commands` | Commandes personnalisées |
| `cortex-hooks` | Système de hooks |
| `cortex-plugins` | Système de plugins |
| `cortex-mcp-client` | Client MCP |
| `cortex-mcp-server` | Serveur MCP |
| `cortex-mcp-types` | Types MCP |
| `cortex-lsp` | Intégration LSP |
| `cortex-review` | Code review |
| `cortex-share` | Partage de sessions |
| `cortex-compact` | Compaction de contexte |
| `cortex-ghost` | Système de checkpoints |
| `cortex-snapshot` | Snapshots de fichiers |
| `cortex-network-proxy` | Proxy réseau sécurisé |
| `cortex-shell-snapshot` | Snapshot d'état shell |
| `cortex-sandbox` | Sandboxing multi-plateforme |
| `cortex-linux-sandbox` | Sandbox Linux (Landlock+seccomp) |
| `cortex-windows-sandbox` | Sandbox Windows |
| `cortex-execpolicy` | Politiques d'exécution |
| `cortex-apply-patch` | Application de patches |
| `cortex-batch` | Opérations batch |
| `cortex-collab` | Mode collaboration |
| `cortex-ollama` | Support Ollama |
| `cortex-lmstudio` | Support LM Studio |
| `cortex-login` | Authentification |
| `cortex-update` | Mises à jour |
| `cortex-app-server` | Serveur HTTP API |
| `cortex-otel` | OpenTelemetry |
| `cortex-ratelimits` | Rate limiting |
| `cortex-feedback` | Feedback utilisateur |
| `cortex-experimental` | Fonctionnalités expérimentales |
| `cortex-migrations` | Migrations de données |
| `cortex-process-hardening` | Hardening de processus |
| `cortex-file-search` | Recherche de fichiers |
| `cortex-gui` | Interface graphique Tauri |
| `cortex-tui-capture` | Capture d'écran TUI |
| `cortex-keyring-store` | Stockage de clés |
| `cortex-exec` | Exécution headless |

---

*Mise à jour effectuée le 2026-01-27 (Session 8 - Vérification Cortex-CLI)*
*Sources consultées: code.claude.com/docs, docs.factory.ai, opencode.ai, developers.openai.com/codex, GitHub releases*
