# AGENT 1 - Analyse des Composants Core et App Shell

## Mission
Analyser les fichiers principaux de l'application pour détecter les erreurs TypeScript, problèmes de null/undefined, et problèmes d'hydratation SSR/Tauri.

## Fichiers à Analyser (11 fichiers)

### 1. `src/App.tsx`
- **Tâche**: Vérifier la gestion des états initiaux et le rendu conditionnel
- **Focus**: 
  - Accès à des propriétés sur des valeurs potentiellement undefined
  - Problèmes de `.length` sur des arrays non vérifiés
  - Compatibilité Tauri (window.__TAURI__)
  - Gestion des erreurs dans les effects

### 2. `src/AppCore.tsx`
- **Tâche**: Analyser le cycle de vie et les subscriptions
- **Focus**:
  - Memory leaks potentiels dans les cleanup functions
  - Race conditions dans les async operations
  - Vérification des états avant accès aux propriétés

### 3. `src/AppShell.tsx`
- **Tâche**: Vérifier l'intégration shell avec Tauri
- **Focus**:
  - IPC calls et leur gestion d'erreur
  - Window state management
  - Event listeners cleanup

### 4. `src/index.tsx`
- **Tâche**: Analyser le point d'entrée
- **Focus**:
  - Hydratation SSR si applicable
  - Initialisation du root element
  - Error boundaries

### 5. `src/components/ErrorBoundary.tsx`
- **Tâche**: Vérifier la robustesse du error handling
- **Focus**:
  - Catch de toutes les erreurs
  - Recovery mechanisms
  - State restoration

### 6. `src/components/Layout.tsx` (112KB - fichier majeur)
- **Tâche**: Analyse approfondie du layout principal
- **Focus**:
  - Accès à des refs potentiellement null
  - Resize handlers et cleanup
  - Conditional rendering sécurisé
  - Performance issues (re-renders excessifs)

### 7. `src/context/LayoutContext.tsx`
- **Tâche**: Analyser le contexte de layout
- **Focus**:
  - Default values pour éviter undefined
  - Provider mounting order
  - State synchronization

### 8. `src/layout/index.ts`
- **Tâche**: Vérifier les exports
- **Focus**:
  - Circular dependencies
  - Type exports

### 9. `src/layout/engine/LayoutStore.ts`
- **Tâche**: Analyser le store de layout
- **Focus**:
  - Immutabilité des updates
  - Action handlers
  - Selectors safety

### 10. `src/layout/containers/Panel.tsx`
- **Tâche**: Analyser le composant Panel
- **Focus**:
  - Refs management
  - Event handling
  - Children validation

### 11. `src/layout/containers/SplitView.tsx`
- **Tâche**: Analyser le split view
- **Focus**:
  - Resize calculations
  - Children array access
  - DOM measurements

## Patterns d'Erreurs à Rechercher

```typescript
// 1. Accès non sécurisé à .length
items.length // Si items peut être undefined

// 2. Optional chaining manquant
props.data.items // Devrait être props.data?.items

// 3. Non-null assertion dangereuse
element!.focus() // Si element peut être null

// 4. Array methods sur undefined
data.map(...) // Si data n'est pas initialisé

// 5. Destructuring sans defaults
const { items } = props // Si items peut être undefined
```

## Checklist d'Analyse

- [ ] Vérifier tous les accès `.length` et `.map()` sur des arrays
- [ ] Vérifier l'utilisation de optional chaining (`?.`)
- [ ] Vérifier les valeurs par défaut dans les destructurations
- [ ] Vérifier les refs (null checks avant utilisation)
- [ ] Vérifier les cleanup functions dans les effects
- [ ] Vérifier la compatibilité Tauri (window.__TAURI__ guards)
- [ ] Vérifier les types des props (strictNullChecks)
- [ ] Identifier les imports non utilisés (TS6133)
- [ ] Vérifier les conversions de types incompatibles (TS2322)

## Rapport Attendu

Pour chaque fichier, documenter:
1. **Erreurs trouvées** avec numéro de ligne
2. **Sévérité** (Critique/Majeure/Mineure)
3. **Correction proposée**
4. **Impact potentiel en runtime**
