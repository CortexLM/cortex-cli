# AGENT 3 - Analyse des Composants Terminal

## Mission
Analyser tous les composants liés au terminal pour détecter les erreurs TypeScript, problèmes xterm.js, et intégration Tauri PTY.

## Fichiers à Analyser (11 fichiers)

### 1. `src/components/TerminalPanel.tsx` (104KB - fichier majeur)
- **Erreurs identifiées**:
  - TS2554: Expected 1-2 arguments, but got 0 (lignes 1299, 1301)
- **Focus**:
  - PTY lifecycle management
  - xterm.js integration
  - Terminal resize handling
  - Shell integration

### 2. `src/components/TerminalQuickFix.tsx`
- **Erreurs identifiées**:
  - TS6133: `batch`, `info`, `terminalId` non utilisés
  - TS2322: Type `number | "8px"` incompatible avec CSS type
- **Focus**:
  - Quick fix suggestions
  - Command parsing
  - Error detection

### 3. `src/components/TerminalStickyScroll.tsx`
- **Erreurs identifiées**:
  - TS6133: `FiTerminal`, `FiPlay`, `getTracker` non utilisés
  - TS2484: Export declaration conflicts (5 conflits)
- **Focus**:
  - Command tracking
  - Scroll synchronization
  - Export cleanup

### 4. `src/components/TerminalProfilePicker.tsx`
- **Erreurs identifiées**:
  - TS2786: `IconComponent` cannot be used as JSX component
  - TS2322: Props incompatibles avec IntrinsicAttributes
- **Focus**:
  - Dynamic icon rendering
  - Profile selection
  - Custom profile creation

### 5. `src/components/TerminalSuggest.tsx`
- **Tâche**: Analyser l'autocomplétion terminal
- **Focus**:
  - Suggestion popup positioning
  - Async suggestions
  - Shell-specific completions

### 6. `src/components/TerminalFind.tsx`
- **Tâche**: Analyser la recherche dans le terminal
- **Focus**:
  - xterm addon-search integration
  - Highlight management
  - Navigation

### 7. `src/components/TerminalGroupTabs.tsx`
- **Tâche**: Analyser les onglets de terminal
- **Focus**:
  - Tab state management
  - Drag reordering
  - Split terminal groups

### 8. `src/components/TerminalGroupSplitView.tsx`
- **Tâche**: Analyser le split view terminal
- **Focus**:
  - Resize calculations
  - Focus management
  - Terminal instance sharing

### 9. `src/components/terminal/TerminalLinkProvider.tsx`
- **Tâche**: Analyser le link provider
- **Focus**:
  - Link detection regex
  - File path resolution
  - URL handling

### 10. `src/components/terminal/TerminalImageRenderer.tsx`
- **Tâche**: Analyser le rendu d'images
- **Focus**:
  - iTerm2 image protocol
  - Sixel support
  - Image cleanup

### 11. `src/context/TerminalsContext.tsx` (110KB - fichier majeur)
- **Tâche**: Analyser le contexte terminal
- **Focus**:
  - Terminal instances map
  - PTY process management
  - State synchronization

## Patterns d'Erreurs xterm.js

```typescript
// 1. Terminal instance null
terminal.write(data) // Vérifier terminal existence

// 2. Addon registration
terminal.loadAddon(addon) // Vérifier addon compatibility

// 3. Resize sans dimensions
terminal.resize(cols, rows) // Vérifier cols/rows > 0

// 4. Dispose handling
terminal.dispose() // Vérifier pas d'accès après dispose

// 5. Buffer access
terminal.buffer.active.getLine(y) // Vérifier bounds
```

## Patterns d'Erreurs PTY/Tauri

```typescript
// 1. IPC call sans error handling
await invoke('create_terminal', { ... })
// Devrait avoir try/catch

// 2. Process exit handling
onData((data) => { ... })
// Vérifier si process still alive

// 3. Resize IPC
await invoke('resize_terminal', { id, cols, rows })
// Vérifier id validity
```

## Erreurs CSS Positioning

```typescript
// INCORRECT
style={{ left: position.x, bottom: position.y }}
// Si position.x/y sont des numbers, ajouter 'px'

// CORRECT
style={{ left: `${position.x}px`, bottom: `${position.y}px` }}
```

## Export Conflicts

```typescript
// PROBLÈME: Double export
export interface TrackedCommand { ... }
export { TrackedCommand } // Conflit!

// SOLUTION: Supprimer l'export redondant
```

## Checklist d'Analyse

- [ ] Vérifier tous les accès à `terminal` instance
- [ ] Vérifier les addons xterm (fit, search, webLinks)
- [ ] Vérifier les IPC calls Tauri (invoke)
- [ ] Vérifier les resize handlers
- [ ] Vérifier les dispose/cleanup
- [ ] Vérifier les exports conflicts
- [ ] Vérifier les CSS units pour positioning
- [ ] Vérifier les dynamic component rendering

## Rapport Attendu

Pour chaque fichier, documenter:
1. **Erreurs trouvées** avec numéro de ligne
2. **Catégorie** (TypeScript/xterm/Tauri/CSS)
3. **Correction proposée**
4. **Impact sur UX**
