# AGENT 6 - Analyse des Composants Testing et Coverage

## Mission
Analyser tous les composants liés aux tests et à la couverture de code pour détecter les erreurs TypeScript et problèmes d'affichage.

## Fichiers à Analyser (11 fichiers)

### 1. `src/components/testing/TestExplorer.tsx`
- **Erreurs identifiées**:
  - TS6133: `batch`, `getStatusColor`, `StatusFilterButton`, `collapseAll` non utilisés
  - TS2769: No overload matches - `Set<unknown>` vs `Set<string>`
- **Focus**:
  - Test tree rendering
  - Run/debug actions
  - Status filtering

### 2. `src/components/testing/CoverageBars.tsx`
- **Erreurs identifiées**:
  - TS6133: `onCleanup`, `isHovered`, `bgColor`, `isNegative` non utilisés
  - TS2322: SVG attribute type error - `stroke-dasharray: number` vs `string`
- **Focus**:
  - Progress indicators
  - SVG rendering
  - Animation

### 3. `src/components/testing/CoverageView.tsx`
- **Erreurs identifiées**:
  - TS6133: Multiple non utilisés:
    - `batch`, `onMount`, `onCleanup`
    - `FiFolder`, `FiChevronRight`
    - `CoverageStats`, `CoverageChange`
    - `expandedFolders`, `fileTree`, `toggleFolder`, `getTrendIndicator`
- **Focus**:
  - Coverage tree display
  - File-level coverage
  - Trend indicators

### 4. `src/components/testing/TestCoverageOverlay.tsx`
- **Tâche**: Analyser l'overlay de couverture
- **Focus**:
  - Editor decoration
  - Line-level coverage
  - Color coding

### 5. `src/components/testing/TestDecorations.tsx`
- **Tâche**: Analyser les décorations de test
- **Focus**:
  - Gutter icons
  - Inline indicators
  - Click handlers

### 6. `src/components/testing/TestOutputPanel.tsx`
- **Tâche**: Analyser le panel de sortie
- **Focus**:
  - ANSI color parsing
  - Error highlighting
  - Stack trace links

### 7. `src/context/TestingContext.tsx` (68KB)
- **Tâche**: Analyser le contexte de testing
- **Focus**:
  - Test discovery
  - Test execution
  - Result storage
  - Watch mode

### 8. `src/hooks/useTaskSubscription.ts`
- **Tâche**: Analyser le hook de subscription
- **Focus**:
  - Task state updates
  - Cleanup on unmount
  - Error handling

### 9. `src/components/debug/DebugHoverWidget.tsx`
- **Tâche**: Analyser le hover widget debug
- **Focus**:
  - Variable inspection
  - Expression evaluation
  - Positioning

### 10. `src/components/debug/ExceptionWidget.tsx`
- **Tâche**: Analyser le widget d'exception
- **Focus**:
  - Exception display
  - Stack trace
  - Source navigation

### 11. `src/components/debug/BreakpointsView.tsx`
- **Tâche**: Analyser la vue des breakpoints
- **Focus**:
  - Breakpoint list
  - Enable/disable
  - Conditions

## Erreurs SVG Attributes

```typescript
// PROBLÈME: SVG attributes numériques
<circle
  stroke-dasharray={circumference}  // number
  stroke-dashoffset={offset}        // number
/>

// SOLUTION: Convertir en string
<circle
  stroke-dasharray={String(circumference)}
  stroke-dashoffset={String(offset)}
/>

// OU utiliser template literals
<circle
  stroke-dasharray={`${circumference}`}
  stroke-dashoffset={`${offset}`}
/>
```

## Erreurs Set<unknown> vs Set<string>

```typescript
// PROBLÈME
const [expanded, setExpanded] = createSignal<Set<string>>(new Set())
setExpanded(new Set()) // Set<unknown>!

// SOLUTION: Spécifier le type
setExpanded(new Set<string>())

// OU dans la création
const [expanded, setExpanded] = createSignal(new Set<string>())
```

## Pattern pour Variables Non Utilisées (Code Préparatoire)

```typescript
// Si c'est du code préparatoire pour une feature future:
// Option 1: Préfixer avec underscore
const _collapseAll = () => { ... }

// Option 2: Supprimer et réimplémenter plus tard

// Option 3: Commenter avec TODO
// TODO: Implement when feature is ready
// const collapseAll = () => { ... }
```

## Test Coverage Display Patterns

```typescript
// Vérifier les pourcentages
const percentage = covered / total * 100
// Si total = 0, NaN!

// SOLUTION
const percentage = total > 0 ? (covered / total * 100) : 0
```

## Checklist d'Analyse

- [ ] Vérifier les SVG attribute types
- [ ] Vérifier les Set<T> generics
- [ ] Vérifier les calculs de pourcentage (division par zéro)
- [ ] Vérifier les imports non utilisés
- [ ] Vérifier les fonctions non utilisées
- [ ] Vérifier les cleanup functions
- [ ] Vérifier l'ANSI parsing
- [ ] Vérifier les stack trace parsing

## Rapport Attendu

Pour chaque fichier, documenter:
1. **Erreurs de types** (SVG, Set, etc.)
2. **Code mort** à supprimer
3. **Edge cases** non gérés
4. **Tests unitaires** recommandés
