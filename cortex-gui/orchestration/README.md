# 🎯 Orchestration d'Analyse GUI - Cortex Desktop

## Vue d'Ensemble

Ce dossier contient la documentation d'orchestration pour analyser l'ensemble du GUI Cortex Desktop avec **10 agents** travaillant en parallèle sur **110 analyses** distinctes (11 fichiers/domaines par agent).

## 🚨 Erreurs Identifiées (Typecheck)

Les erreurs TypeScript suivantes ont été identifiées via `tsc --noEmit`:

### Types d'erreurs communes

| Code | Description | Occurrences |
|------|-------------|-------------|
| TS6133 | Variable/Import déclaré mais non utilisé | ~150+ |
| TS2322 | Type incompatible | ~20 |
| TS2561 | CSS property (camelCase vs kebab-case) | ~5 |
| TS2345 | Argument type incompatible | ~5 |
| TS2769 | No overload matches | ~3 |
| TS2786 | Cannot be used as JSX component | ~2 |
| TS2484 | Export declaration conflicts | ~5 |
| TS2554 | Expected X arguments, got Y | ~2 |
| TS18047 | Possibly null | ~1 |

## 📋 Agents et Responsabilités

| Agent | Domaine | Fichiers | Priorité |
|-------|---------|----------|----------|
| [AGENT1](./AGENT1.md) | Core & App Shell | 11 | 🔴 Haute |
| [AGENT2](./AGENT2.md) | Editor Components | 11 | 🔴 Haute |
| [AGENT3](./AGENT3.md) | Terminal Components | 11 | 🔴 Haute |
| [AGENT4](./AGENT4.md) | Git Components | 11 | 🟡 Moyenne |
| [AGENT5](./AGENT5.md) | Settings Components | 11 | 🟡 Moyenne |
| [AGENT6](./AGENT6.md) | Testing & Coverage | 11 | 🟡 Moyenne |
| [AGENT7](./AGENT7.md) | UI & Extensions | 11 | 🟢 Normale |
| [AGENT8](./AGENT8.md) | Contexts & Hooks | 11 | 🟢 Normale |
| [AGENT9](./AGENT9.md) | AI & Chat | 11 | 🟢 Normale |
| [AGENT10](./AGENT10.md) | Remote, Viewers & Misc | 11 | 🟢 Normale |

## 🔍 Catégories d'Analyse

### 1. Erreurs TypeScript Critiques
- Accès à `.length` sur undefined
- Optional chaining manquant
- Type assertions incorrectes
- Arguments manquants

### 2. Erreurs CSS-in-JS (SolidJS)
```typescript
// ❌ INCORRECT
style={{ borderRadius: '4px' }}

// ✅ CORRECT (SolidJS utilise kebab-case)
style={{ 'border-radius': '4px' }}
```

### 3. Imports Non Utilisés
- Icons (solid-icons/fi)
- Hooks (createEffect, onMount, etc.)
- Types et interfaces

### 4. Variables Non Utilisées
- Destructurations partielles
- Index dans les iterations
- Rest spreads non utilisés

### 5. Problèmes d'Hydratation/Tauri
- `window.__TAURI__` guards
- SSR compatibility
- IPC error handling

### 6. Memory Leaks Potentiels
- Event listeners non nettoyés
- Subscriptions sans cleanup
- Timers sans clearTimeout

## 🛠️ Instructions pour les Agents

### Étape 1: Analyse
1. Lire le fichier AGENT{X}.md assigné
2. Pour chaque fichier listé:
   - Exécuter l'analyse TypeScript
   - Identifier les patterns problématiques
   - Documenter les erreurs trouvées

### Étape 2: Documentation
Pour chaque erreur trouvée, documenter:
```markdown
### [NomFichier.tsx] Ligne XX

**Erreur**: TS2322 - Type 'X' is not assignable to type 'Y'

**Sévérité**: Critique/Majeure/Mineure

**Code actuel**:
```typescript
const value: Y = x as X
```

**Correction proposée**:
```typescript
const value: Y = x satisfies Y
```

**Impact runtime**: Description de l'impact potentiel
```

### Étape 3: Rapport
Créer un fichier `AGENT{X}_REPORT.md` avec:
1. Résumé des erreurs trouvées
2. Corrections proposées
3. Tests recommandés
4. Estimations de temps de correction

## 📊 Métriques de Succès

- [ ] 100% des fichiers analysés
- [ ] 0 erreur TypeScript restante
- [ ] 0 warning lint
- [ ] Tests passent
- [ ] Pas de régression UX

## 🔄 Workflow Git Recommandé

```bash
# Pour chaque agent
git checkout -b fix/gui-analysis-agent-{X}

# Faire les corrections
# ...

# Commit
git add .
git commit -m "fix(gui): resolve TypeScript errors in [domain]"

# PR
gh pr create --title "fix(gui): AGENT{X} analysis fixes" --body "..."
```

## 📝 Notes Importantes

1. **SolidJS ≠ React**: Les patterns sont différents
   - Pas de `key` prop sur les éléments
   - CSS en kebab-case dans `style`
   - `For`/`Index` au lieu de `.map()`

2. **Tauri Integration**: Toujours vérifier
   - `window.__TAURI__` existence
   - `invoke()` error handling
   - Platform-specific code

3. **Monaco Editor**: Attention aux
   - Editor instance lifecycle
   - Model null checks
   - Decoration cleanup

## 🎯 Total des Analyses

| Catégorie | Count |
|-----------|-------|
| Agents | 10 |
| Fichiers/Agent | 11 |
| **Total Analyses** | **110** |
