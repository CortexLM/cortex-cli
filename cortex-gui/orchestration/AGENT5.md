# AGENT 5 - Analyse des Composants Settings

## Mission
Analyser tous les composants de paramètres pour détecter les erreurs TypeScript, problèmes de validation, et persistance.

## Fichiers à Analyser (11 fichiers)

### 1. `src/components/SettingsDialog.tsx` (84KB)
- **Erreurs identifiées**:
  - TS6133: Multiple imports non utilisés:
    - `FiExternalLink`, `FiDownload`, `FiUpload`, `Select`
  - TS6133: Variables non utilisées:
    - `theme`, `supermavenApiKey`, `setSupermavenApiKey`
    - `showSupermavenKey`, `setShowSupermavenKey`, `contentRef`, `source`
- **Focus**:
  - Settings organization
  - Form validation
  - Settings persistence

### 2. `src/components/settings/ThemeCustomizer.tsx`
- **Erreurs identifiées**:
  - TS6133: `batch`, `FormGroup` non utilisés
  - TS2322: Type incompatible (6 erreurs):
    - `ThemeColors` vs `Record<string, string>`
    - `EditorColors` vs `Record<string, string>`
    - `SyntaxColors` vs `Record<string, string>`
    - `TerminalColors` vs `Record<string, string>`
- **Focus**:
  - Color picker integration
  - Theme preview
  - Type safety for color objects

### 3. `src/components/settings/ThemePreview.tsx`
- **Erreurs identifiées**:
  - TS6133: `createEffect`, `isDark`, `applyPreviewedTheme` non utilisés
- **Focus**:
  - Live preview
  - Theme application
  - Color calculations

### 4. `src/components/settings/ProfileManager.tsx`
- **Erreurs identifiées**:
  - TS6133: `ProfileMetadata`, `FiUser` non utilisés
  - TS2561: CSS properties incorrectes:
    - `accentColor` → `accent-color`
    - `fontWeight` → `font-weight`
    - `borderColor` → `border-color`
- **Focus**:
  - Profile CRUD
  - Profile switching
  - CSS-in-JS typing

### 5. `src/components/settings/SettingsSyncPanel.tsx`
- **Erreurs identifiées**:
  - TS6133: `Select`, `Checkbox`, `setUsername` non utilisés
- **Focus**:
  - Sync configuration
  - Conflict resolution
  - Remote settings

### 6. `src/components/settings/EditorSettingsPanel.tsx`
- **Erreur identifiée**: TS6133 - `Select` non utilisé
- **Focus**:
  - Editor options
  - Font settings
  - Behavior settings

### 7. `src/components/settings/TerminalSettingsPanel.tsx`
- **Erreur identifiée**: TS6133 - `Select` non utilisé
- **Focus**:
  - Terminal profiles
  - Shell configuration
  - Environment variables

### 8. `src/components/settings/KeymapEditor.tsx`
- **Erreurs identifiées**:
  - TS6133: `keyboardEventToKeystroke`, `props` non utilisés
- **Focus**:
  - Keybinding editor
  - Conflict detection
  - Custom shortcuts

### 9. `src/components/settings/FormComponents.tsx`
- **Erreur identifiée**: TS6133 - `onMount` non utilisé
- **Focus**:
  - Form field components
  - Validation
  - Accessibility

### 10. `src/components/settings/ProductIconThemeSelector.tsx`
- **Erreurs identifiées**:
  - TS6133: `theme`, `productIconTheme` non utilisés
- **Focus**:
  - Icon theme selection
  - Preview
  - Application

### 11. `src/context/SettingsContext.tsx` (82KB)
- **Tâche**: Analyser le contexte de settings
- **Focus**:
  - Settings schema
  - Default values
  - Migration
  - Persistence (Tauri store)

## Erreurs CSS-in-JS SolidJS

```typescript
// INCORRECT - SolidJS utilise kebab-case
style={{ 
  accentColor: 'blue',
  fontWeight: 'bold',
  borderColor: 'red'
}}

// CORRECT
style={{ 
  'accent-color': 'blue',
  'font-weight': 'bold',
  'border-color': 'red'
}}
```

## Erreurs de Types pour Records

```typescript
// PROBLÈME
interface ThemeColors {
  background: string;
  foreground: string;
  // propriétés spécifiques
}

function applyColors(colors: Record<string, string>) { ... }
applyColors(themeColors) // Error: index signature missing

// SOLUTION 1: Index signature
interface ThemeColors {
  background: string;
  foreground: string;
  [key: string]: string;
}

// SOLUTION 2: Type assertion
applyColors(themeColors as Record<string, string>)

// SOLUTION 3: Change function signature
function applyColors(colors: ThemeColors | Record<string, string>) { ... }
```

## Settings Validation Pattern

```typescript
// PROBLÈME: Pas de validation
const fontSize = settings.editor.fontSize
// Peut être undefined ou invalide

// SOLUTION: Validation avec defaults
const fontSize = settings.editor?.fontSize ?? 14
// Ou avec schema validation
const validated = settingsSchema.parse(settings)
```

## Checklist d'Analyse

- [ ] Vérifier tous les imports non utilisés
- [ ] Vérifier les CSS properties (kebab-case)
- [ ] Vérifier les types Record<string, string>
- [ ] Vérifier la validation des settings
- [ ] Vérifier les valeurs par défaut
- [ ] Vérifier la persistance (localStorage/Tauri store)
- [ ] Vérifier les migrations de settings
- [ ] Vérifier les form validations

## Rapport Attendu

Pour chaque fichier, documenter:
1. **Erreurs CSS** à corriger
2. **Erreurs de types** avec solution
3. **Imports à nettoyer**
4. **Validation manquante**
