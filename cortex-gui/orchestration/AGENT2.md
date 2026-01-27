# AGENT 2 - Analyse des Composants Editor

## Mission
Analyser tous les composants liés à l'éditeur de code pour détecter les erreurs TypeScript, problèmes Monaco Editor, et intégration LSP.

## Fichiers à Analyser (11 fichiers)

### 1. `src/components/editor/CodeEditor.tsx` (Priorité Haute - Erreurs connues)
- **Erreurs TypeScript identifiées**:
  - TS6133: Variables déclarées mais non lues (`closeMatch`, `pasteStartPosition`, `e`, `finalColumn`, `originalSelections`)
  - TS2322: Type incompatible pour `showUnused` (true vs "none" | "scroll" | "mouseover")
  - TS2322: Type incompatible `Record<string, boolean>` vs `Record<string, true>`
  - TS2352: Conversion CustomEvent incorrecte
  - TS2345: ICodeEditor vs IStandaloneCodeEditor incompatible
- **Focus**:
  - Monaco Editor API usage
  - Event listeners typing
  - Editor instance lifecycle

### 2. `src/components/editor/EditorPanel.tsx`
- **Erreur identifiée**: TS2561 - `borderRadius` devrait être `border-radius` dans CSSProperties
- **Focus**:
  - Style objects typing
  - Panel lifecycle

### 3. `src/components/editor/TabBar.tsx`
- **Erreur identifiée**: TS6133 - `state` déclaré mais non lu
- **Focus**:
  - Tab management
  - Drag and drop

### 4. `src/components/editor/MultiBuffer.tsx`
- **Erreurs identifiées**:
  - TS6133: `Breadcrumbs` importé mais non utilisé
  - TS6192: Import declaration entièrement non utilisé
  - TS6133: `props` déclaré mais non lu
- **Focus**:
  - Buffer management
  - Split views

### 5. `src/components/editor/LanguageTools.tsx`
- **Erreurs identifiées**:
  - TS6133: `Position` déclaré mais non lu
  - TS2345: Argument `string | null` vs `IDisposable`
- **Focus**:
  - LSP integration
  - Language features

### 6. `src/components/editor/FindReplaceWidget.tsx`
- **Tâche**: Vérifier la recherche/remplacement
- **Focus**:
  - Input validation
  - Regex handling
  - Match highlighting

### 7. `src/components/editor/RenameWidget.tsx`
- **Tâche**: Vérifier le renommage
- **Focus**:
  - LSP rename requests
  - Preview changes
  - Undo handling

### 8. `src/components/editor/DiffEditor.tsx`
- **Tâche**: Analyser le diff editor
- **Focus**:
  - Monaco DiffEditor API
  - Original/Modified content
  - Navigation between changes

### 9. `src/components/editor/VimMode.tsx`
- **Tâche**: Analyser le mode Vim
- **Focus**:
  - Keybinding conflicts
  - Mode state management
  - Command parsing

### 10. `src/components/editor/LSPIntegration.tsx`
- **Tâche**: Analyser l'intégration LSP
- **Focus**:
  - Connection lifecycle
  - Request/response handling
  - Error recovery

### 11. `src/components/editor/PeekWidget.tsx`
- **Tâche**: Analyser le widget de preview
- **Focus**:
  - Positioning
  - Embedded editor
  - Navigation

## Patterns d'Erreurs Monaco Editor

```typescript
// 1. Editor instance peut être null
editorInstance.getModel() // Vérifier editorInstance

// 2. Model peut être null
editor.getModel()!.getValue() // Dangereux

// 3. Selection peut être undefined
editor.getSelection().startLineNumber // Vérifier selection

// 4. Range validation
new monaco.Range(start, 1, end, 1) // Vérifier start <= end

// 5. Decorations lifetime
const decorations = editor.deltaDecorations([], [...])
// Cleanup needed in onCleanup

// 6. CustomEvent typing
addEventListener('command', (e: CustomEvent<{command: string}>) => ...)
// Nécessite cast explicite
```

## Erreurs CSS-in-JS

```typescript
// INCORRECT - camelCase dans style JSX SolidJS
style={{ borderRadius: '4px' }}

// CORRECT - kebab-case pour SolidJS
style={{ 'border-radius': '4px' }}
```

## Checklist d'Analyse

- [ ] Vérifier tous les accès à `editor` instance (null check)
- [ ] Vérifier les accès à `model` (peut être null)
- [ ] Vérifier les selections et ranges
- [ ] Vérifier les decorations cleanup
- [ ] Vérifier les event listeners typing
- [ ] Vérifier les style properties (camelCase vs kebab-case)
- [ ] Vérifier les imports non utilisés
- [ ] Vérifier les disposables (IDisposable) cleanup

## Rapport Attendu

Pour chaque fichier, documenter:
1. **Erreurs trouvées** avec numéro de ligne
2. **Type d'erreur** (TypeScript/Runtime/Style)
3. **Correction proposée**
4. **Tests recommandés**
