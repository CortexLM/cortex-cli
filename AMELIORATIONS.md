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
*Sources: docs.anthropic.com, docs.factory.ai, opencode.ai, github.com/openai/codex*
