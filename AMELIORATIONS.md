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

---

## 1. Résumé Exécutif

### Fonctionnalités Critiques Absentes de Cortex-CLI

| Fonctionnalité | Claude Code | Droid | OpenCode | Codex | Cortex-CLI |
|----------------|:-----------:|:-----:|:--------:|:-----:|:----------:|
| **Subagents/Multi-Agent** | ✅ | ✅ | ❌ | ✅ | ❌ |
| **Background Agents (Async)** | ✅ | ✅ | ❌ | ❌ | ❌ |
| **Chrome/Browser Integration** | ✅ | ❌ | ❌ | ❌ | ❌ |
| **Custom Slash Commands** | ✅ | ✅ | ✅ | ❌ | ❌ |
| **Plan Mode (Read-only)** | ✅ | ✅ | ✅ | ✅ | ❌ |
| **Undo/Redo Commands** | ✅ | ❌ | ✅ | ✅ | ⚠️ Ghost |
| **Session Sharing/Teleport** | ✅ | ❌ | ✅ | ❌ | ❌ |
| **IDE Integrations** | ✅ | ✅ | ✅ | ✅ | ⚠️ ACP |
| **Spec Mode** | ❌ | ✅ | ❌ | ❌ | ❌ |
| **Question Tool** | ❌ | ❌ | ✅ | ❌ | ❌ |
| **LSP Integration** | ❌ | ❌ | ✅ | ❌ | ⚠️ Partiel |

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

### 3.2 Custom Slash Commands 🔴 CRITIQUE

**Description:** Commandes personnalisées définies en Markdown ou scripts exécutables.

**Localisation:**
- Projet: `<repo>/.factory/commands/`
- Personnel: `~/.factory/commands/`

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

**Statut Cortex-CLI:** ❌ Non implémenté

---

### 3.3 Custom Droids (Subagents) 🔴 CRITIQUE

**Description:** Subagents réutilisables définis en Markdown.

**Localisation:**
- Projet: `<repo>/.factory/droids/`
- Personnel: `~/.factory/droids/`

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

### 5.1 Network Proxy Avancé 🔴 CRITIQUE

**Description:** Proxy réseau avec politiques de sécurité.

- Protection SSRF complète
- Patterns de domaines (wildcards `*`, `**`)
- Modes réseau (Full, Limited, Disabled)
- DNS rebinding protection

**Statut Cortex-CLI:** ❌ Non implémenté

---

### 5.2 Shell Snapshot System 🟠 IMPORTANT

**Description:** Capture de l'état du shell pour restauration rapide.

- Variables, fonctions, aliases, options
- Évite le rechargement de .bashrc/.zshrc
- Performance améliorée

**Statut Cortex-CLI:** ❌ Non implémenté

---

### 5.3 TUI Backtracking 🟠 IMPORTANT

**Description:** Navigation dans l'historique de conversation avec undo granulaire.

- Esc (1x) → Prime le mode
- Esc (2x) → Ouvre l'overlay
- ←/→ → Naviguer dans les messages
- Enter → Confirmer le rollback

**Statut Cortex-CLI:** ❌ Non implémenté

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
| Custom slash commands | ❌ | ✅ | ✅ | ✅ | ❌ |
| Plan mode | ❌ | ✅ | ✅ | ✅ | ✅ |
| Undo/redo | ⚠️ | ✅ | ❌ | ✅ | ✅ |
| Session sharing | ❌ | ✅ | ❌ | ✅ | ❌ |
| Browser integration | ❌ | ✅ | ❌ | ❌ | ❌ |
| Question tool | ❌ | ❌ | ❌ | ✅ | ❌ |
| LSP advanced | ⚠️ | ❌ | ❌ | ✅ | ❌ |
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

*Mise à jour effectuée le 2026-01-27*
