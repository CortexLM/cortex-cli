# Cortex-CLI Orchestration Plan

## Overview

Ce répertoire contient les fichiers de mission pour chaque agent autonome responsable de l'implémentation des fonctionnalités manquantes dans Cortex-CLI, identifiées dans `AMELIORATIONS.md`.

## Principes d'Orchestration

### Règles Fondamentales

1. **Autonomie Totale** - Chaque agent travaille de manière indépendante sans attendre les autres
2. **Pas de Dépendances Inter-Agents** - Les tâches séquentielles sont regroupées dans un seul agent
3. **Scope Clair** - Chaque agent a un domaine bien défini avec des critères de succès mesurables
4. **Isolation** - Chaque agent modifie des fichiers différents pour éviter les conflits
5. **PRs Distinctes** - Chaque agent crée sa propre PR sur le repo cible

### Structure des Agents

| Agent | Domaine | Priorité | Effort |
|-------|---------|----------|--------|
| AGENT_1 | Multi-Agent System & Subagents | 🔴 Critique | Élevé |
| AGENT_2 | Network Proxy & Sécurité | 🔴 Critique | Élevé |
| AGENT_3 | Plan Mode & Spec Mode | 🔴 Critique | Moyen |
| AGENT_4 | Custom Slash Commands | 🔴 Critique | Moyen |
| AGENT_5 | Hooks System Extension | 🟠 Important | Moyen |
| AGENT_6 | TUI Backtracking & UX | 🟠 Important | Moyen |
| AGENT_7 | Session & History Features | 🟡 Utile | Bas |
| AGENT_8 | CLI Help & Validation | 🟡 Utile | Bas |
| AGENT_9 | Frontend Dashboard (cortex-app) | 🟠 Important | Moyen |
| AGENT_10 | Backend API (cortex-app) | 🟠 Important | Moyen |

## Règles de Sécurité Globales

### À Respecter

1. **Audit Trail** - Logger toutes les actions sensibles (exécution shell, réseau, fichiers)
2. **Validation des Entrées** - Valider tous les inputs utilisateur
3. **Principe du Moindre Privilège** - Ne demander que les permissions nécessaires
4. **Isolation Sandbox** - Toutes les exécutions shell dans un sandbox
5. **Pas de Secrets en Clair** - Utiliser le keyring pour les tokens/API keys

### À Ne Jamais Faire

1. ❌ Exposer des chemins absolus système
2. ❌ Exécuter du code non-sandboxé
3. ❌ Logger des credentials ou tokens
4. ❌ Ignorer les erreurs d'authentification
5. ❌ Permettre l'accès réseau sans validation de domaine

## Workflow de Contribution

### Pour cortex-cli (ce repo)

```bash
# Chaque agent crée sa branche
git checkout -b feature/agent-X-description
# Commits atomiques avec messages descriptifs
git commit -m "feat(module): description courte"
# PR vers master avec template
gh pr create --title "feat: description" --body "..."
```

### Pour cortex-app (repo externe)

```bash
# Clone et branche
git clone https://github.com/CortexLM/cortex-app
cd cortex-app
git checkout -b feature/agent-X-cortex-app-changes
# PRs non-mergées comme demandé
gh pr create --draft
```

## Fichiers de Mission

- `AGENT_1_MULTIAGENT.md` - Système multi-agent complet
- `AGENT_2_SECURITY.md` - Proxy réseau et sécurité sandbox
- `AGENT_3_MODES.md` - Plan mode et Spec mode
- `AGENT_4_COMMANDS.md` - Custom slash commands et droids
- `AGENT_5_HOOKS.md` - Extension du système de hooks
- `AGENT_6_TUI.md` - Backtracking TUI et améliorations UX
- `AGENT_7_SESSIONS.md` - Features sessions et historique
- `AGENT_8_CLI.md` - Help text et validation CLI
- `AGENT_9_FRONTEND.md` - Modifications dashboard/admin frontend
- `AGENT_10_BACKEND.md` - Modifications API backend

## Critères de Succès Globaux

- [ ] Tous les tests existants passent (`cargo test`)
- [ ] Pas de warnings de compilation (`cargo check`)
- [ ] Code formaté (`cargo fmt --check`)
- [ ] Documentation mise à jour
- [ ] PRs créées et prêtes pour review

---

*Généré le 2026-01-27*
