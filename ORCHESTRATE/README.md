# Cortex-CLI Orchestration Plan

## Overview

Ce répertoire contient les fichiers de mission pour chaque agent autonome responsable de l'implémentation des fonctionnalités manquantes dans Cortex-CLI, identifiées dans `AMELIORATIONS.md`.

**Mise à jour:** 2026-01-27

## État Actuel du Projet

Cortex-CLI a déjà implémenté de nombreuses fonctionnalités critiques:

### ✅ Fonctionnalités Implémentées

| Fonctionnalité | Crate | État |
|----------------|-------|:----:|
| Custom Slash Commands | `cortex-commands` | ✅ |
| Agents System & Routing | `cortex-agents` | ✅ |
| Spec/Plan Mode | `cortex-agents/spec/` | ✅ |
| Hooks System (12 events) | `cortex-hooks` | ✅ |
| Prompt-Based Hooks | `cortex-hooks/prompt_hook.rs` | ✅ |
| Session Env Persistence | `cortex-hooks/session_env.rs` | ✅ |
| Network Proxy | `cortex-network-proxy` | ✅ |
| Share Sessions | `cortex-share` | ✅ |
| Code Review | `cortex-review` | ✅ |
| Context Compaction | `cortex-compact` | ✅ |
| Undo/Redo | `cortex-ghost` | ✅ |
| TUI Backtracking | `cortex-tui/backtrack.rs` | ✅ |
| LSP Integration | `cortex-lsp` | ✅ |
| Question Tool | `cortex-tui/question.rs` | ✅ |
| Mentions/@ System | `cortex-tui/mentions.rs` | ✅ |
| Collaboration Modes | `cortex-tui/collaboration_modes.rs` | ✅ |
| Sandbox (Linux/Windows) | `cortex-sandbox` | ✅ |
| MCP Client/Server | `cortex-mcp-*` | ✅ |
| Plugins | `cortex-plugins` | ✅ |
| Local Models | `cortex-ollama`, `cortex-lmstudio` | ✅ |

### ❌ Fonctionnalités Exclues de ce Plan

**Par directive utilisateur, les fonctionnalités suivantes ne sont PAS à implémenter:**
1. ~~Chrome/Browser Integration~~ - Non requis
2. ~~Provider Support (Anthropic, OpenAI, etc.)~~ - Non requis

---

## Agents Nécessaires (1-10)

### Structure des Agents Mis à Jour

| Agent | Domaine | Priorité | État Actuel | Action |
|-------|---------|:--------:|:-----------:|--------|
| AGENT_1 | Background Agents & Async | 🔴 | ⚠️ Partiel | **Compléter** |
| AGENT_2 | Task DAG System | 🔴 | ❌ | **Créer** |
| AGENT_3 | SDK TypeScript/Python | 🔴 | ❌ | **Créer** |
| AGENT_4 | Slack Integration | 🔴 | ❌ | **Créer** |
| AGENT_5 | Linear/Jira Integration | 🟠 | ❌ | **Créer** |
| AGENT_6 | Auto-Compaction Intelligent | 🟠 | ⚠️ Partiel | **Améliorer** |
| AGENT_7 | /init Auto-AGENTS.md | 🟠 | ⚠️ Partiel | **Améliorer** |
| AGENT_8 | MCP Registry Browser | 🟠 | ❌ | **Créer** |
| AGENT_9 | Skills System Complet | 🟠 | ⚠️ Partiel | **Améliorer** |
| AGENT_10 | Live Task Progress | 🟠 | ❌ | **Créer** |

---

## Description des Agents

### 🔴 AGENT_1: Background Agents & Async Messaging

**Fichier:** `AGENT_1_BACKGROUND_AGENTS.md`

**Objectif:** Implémenter l'exécution véritablement parallèle d'agents en arrière-plan avec communication asynchrone.

**État actuel:**
- `cortex-agents/routing.rs` a `DispatchMode::Background` mais pas d'implémentation réelle
- `AgentMode::Background` existe dans `agent.rs`

**À implémenter:**
- Exécution parallèle via tokio tasks
- Communication async entre agents (channels)
- UI `/tasks` pour monitoring
- Ctrl+B pour lancer en arrière-plan
- Notifications quand un agent termine

**Effort:** 6-8 jours

---

### 🔴 AGENT_2: Task DAG System

**Fichier:** `AGENT_2_TASK_DAG.md`

**Objectif:** Système de gestion de tâches avec graphe de dépendances (DAG) et persistance.

**État actuel:** Non implémenté

**À implémenter:**
- `cortex-agents/src/task/dag.rs` - Graphe de tâches
- `cortex-agents/src/task/persistence.rs` - Sauvegarde sur filesystem
- `cortex-agents/src/task/hydration.rs` - Restauration entre sessions
- Exécution parallèle de tâches indépendantes
- Détection de cycles

**Effort:** 5-6 jours

---

### 🔴 AGENT_3: SDK TypeScript/Python

**Fichier:** `AGENT_3_SDK.md`

**Objectif:** SDK programmatique pour intégrer Cortex dans des applications custom.

**État actuel:** Non implémenté

**À implémenter:**
- `cortex-sdk-ts/` - Package TypeScript/JavaScript
- API pour créer des threads, exécuter des prompts
- Streaming de réponses
- Gestion d'erreurs typée
- Documentation et exemples

**Effort:** 8-10 jours

---

### 🔴 AGENT_4: Slack Integration

**Fichier:** `AGENT_4_SLACK.md`

**Objectif:** Intégration native avec Slack pour interagir avec Cortex dans les channels.

**État actuel:** Non implémenté

**À implémenter:**
- `cortex-integrations/slack/` - Module Slack
- Slack Bot avec événements
- Mentions @cortex dans channels
- Réponses contextuelles
- Configuration OAuth

**Effort:** 6-8 jours

---

### 🟠 AGENT_5: Linear/Jira Integration

**Fichier:** `AGENT_5_LINEAR_JIRA.md`

**Objectif:** Intégrations avec Linear et Jira pour lecture automatique de tickets.

**État actuel:** Non implémenté

**À implémenter:**
- Détection de liens Linear/Jira dans les prompts
- Fetch automatique du contenu des tickets
- Mapping des métadonnées (assignee, status, labels)
- Actions: créer PR, commenter, mettre à jour status

**Effort:** 5-6 jours

---

### 🟠 AGENT_6: Auto-Compaction Intelligent

**Fichier:** `AGENT_6_COMPACTION.md`

**Objectif:** Améliorer la compaction automatique du contexte.

**État actuel:**
- `cortex-compact/` existe avec compactor et summarizer
- Manque trigger automatique à 64-75%

**À implémenter:**
- Déclenchement automatique à seuil configurable
- "Completion buffer" pour raisonnement
- Commande `/compact [prompt]` améliorée
- Métriques de compression

**Effort:** 2-3 jours

---

### 🟠 AGENT_7: /init Auto-AGENTS.md

**Fichier:** `AGENT_7_INIT.md`

**Objectif:** Améliorer la commande `/init` pour générer intelligemment AGENTS.md.

**État actuel:**
- `/init` existe dans le registre de commandes
- Génération basique

**À implémenter:**
- Analyse automatique de la structure du projet
- Détection de patterns de code
- Découverte des commandes build/test
- Support multiple AGENTS.md (hiérarchie)

**Effort:** 3-4 jours

---

### 🟠 AGENT_8: MCP Registry Browser

**Fichier:** `AGENT_8_MCP_REGISTRY.md`

**Objectif:** Browser interactif pour 30+ serveurs MCP pré-configurés.

**État actuel:** Non implémenté

**À implémenter:**
- Registry JSON avec métadonnées des serveurs
- UI dans `/mcp` → "Add from Registry"
- Installation en un clic
- Catégories (Dev, DB, Security, etc.)

**Effort:** 4-5 jours

---

### 🟠 AGENT_9: Skills System Complet

**Fichier:** `AGENT_9_SKILLS.md`

**Objectif:** Système de skills complet avec isolation et hot reloading.

**État actuel:**
- `cortex-plugins/` existe
- Manque skills avec contexte isolé

**À implémenter:**
- Skills avec contexte isolé par session
- Hot reloading sans redémarrage
- SKILL.toml metadata
- Wildcard pattern matching
- Skills auto-allowed

**Effort:** 5-6 jours

---

### 🟠 AGENT_10: Live Task Progress

**Fichier:** `AGENT_10_PROGRESS.md`

**Objectif:** Affichage en temps réel du progrès des tâches.

**État actuel:** Non implémenté

**À implémenter:**
- Widget TUI pour progress
- Affichage des tool calls en cours
- Résultats intermédiaires
- TodoWrite updates live
- Métriques de temps

**Effort:** 3-4 jours

---

## Règles de Contribution

### Pour chaque Agent

1. **Autonomie Totale** - Chaque agent travaille indépendamment
2. **Pas de Dépendances Inter-Agents** - Tâches regroupées pour éviter les blocages
3. **Tests Obligatoires** - Tests unitaires avant merge
4. **Documentation** - Rustdoc complet
5. **PR Individuelle** - Une PR par agent

### Workflow Git

```bash
# Créer branche
git checkout -b feature/agent-X-description

# Commits atomiques
git commit -m "feat(module): description"

# PR vers master
gh pr create --title "feat: description" --body "..."
```

### Sécurité Globale

- ✅ Logger toutes les actions sensibles
- ✅ Valider tous les inputs utilisateur
- ✅ Principe du moindre privilège
- ❌ Ne jamais exposer des chemins système
- ❌ Ne jamais logger des credentials

---

## Estimation Globale

| Priorité | Agents | Effort Total |
|----------|:------:|:------------:|
| 🔴 Critique | 1-4 | 26-32 jours |
| 🟠 Important | 5-10 | 22-28 jours |
| **Total** | **10** | **48-60 jours** |

---

## Fichiers de Mission

| Agent | Fichier | État |
|-------|---------|:----:|
| AGENT_1 | `AGENT_1_BACKGROUND_AGENTS.md` | À mettre à jour |
| AGENT_2 | `AGENT_2_TASK_DAG.md` | À créer |
| AGENT_3 | `AGENT_3_SDK.md` | À créer |
| AGENT_4 | `AGENT_4_SLACK.md` | À créer |
| AGENT_5 | `AGENT_5_LINEAR_JIRA.md` | À créer |
| AGENT_6 | `AGENT_6_COMPACTION.md` | À créer |
| AGENT_7 | `AGENT_7_INIT.md` | À créer |
| AGENT_8 | `AGENT_8_MCP_REGISTRY.md` | À créer |
| AGENT_9 | `AGENT_9_SKILLS.md` | À créer |
| AGENT_10 | `AGENT_10_PROGRESS.md` | À créer |

---

*Généré le 2026-01-27*
*Basé sur l'analyse de AMELIORATIONS.md et de l'état actuel du codebase*
