# AGENT 7 - Analyse des Composants UI et Extensions

## Mission
Analyser les composants UI réutilisables et les composants d'extensions pour détecter les erreurs TypeScript et problèmes de composants.

## Fichiers à Analyser (11 fichiers)

### 1. `src/components/ui/Toggle.tsx`
- **Erreurs identifiées**:
  - TS6133: `createSignal` importé mais non utilisé
  - TS6133: `rest` déclaré 3 fois mais non utilisé
- **Focus**:
  - Toggle state management
  - Accessibility (aria attributes)
  - Spread props handling

### 2. `src/components/ui/Radio.tsx`
- **Erreurs identifiées**:
  - TS6133: `createSignal` importé mais non utilisé
  - TS6133: `rest` déclaré 2 fois mais non utilisé
- **Focus**:
  - Radio group state
  - Keyboard navigation
  - Spread props

### 3. `src/components/ui/Select.tsx`
- **Erreurs identifiées**:
  - TS6133: `rest` non utilisé
  - TS6133: `index` dans iteration non utilisé
- **Focus**:
  - Dropdown state
  - Option rendering
  - Keyboard support

### 4. `src/components/ui/Input.tsx`
- **Erreur identifiée**: TS6133 - `inputRef` déclaré mais non utilisé
- **Focus**:
  - Input validation
  - Ref forwarding
  - Error states

### 5. `src/components/ui/ProgressBar.tsx`
- **Erreurs identifiées**:
  - TS6133: `splitProps`, `startTime` non utilisés
- **Focus**:
  - Progress calculation
  - Animation
  - Indeterminate state

### 6. `src/components/ui/FileIcon.tsx`
- **Erreur identifiée**: TS6133 - `Show` importé mais non utilisé
- **Focus**:
  - Icon resolution
  - File type detection
  - Fallback icons

### 7. `src/components/extensions/ExtensionCard.tsx`
- **Erreurs identifiées**:
  - TS6133: `formatNumber`, `StarRating`, `index` non utilisés
- **Focus**:
  - Extension info display
  - Install/uninstall actions
  - Rating display

### 8. `src/components/extensions/ExtensionMarketplace.tsx`
- **Erreur identifiée**: TS6133 - `ViewportMode` non utilisé
- **Focus**:
  - Search functionality
  - Category filtering
  - Infinite scroll

### 9. `src/components/extensions/ExtensionsPanel.tsx`
- **Erreur identifiée**: TS6133 - `setViewportMode` non utilisé
- **Focus**:
  - Extension list
  - Panel state
  - Quick actions

### 10. `src/components/dev/ComponentPreview.tsx`
- **Erreurs identifiées**:
  - TS6133: `Theme`, `colors` non utilisés
  - TS2322: `size` property incompatible avec IntrinsicAttributes
  - TS2322: `key` property incompatible avec HTMLAttributes<HTMLDivElement>
- **Focus**:
  - Component showcase
  - Theme switching
  - Props playground

### 11. `src/components/viewers/MarkdownPreview.tsx`
- **Erreurs identifiées**:
  - TS6133: `batch`, `ordered`, `exportToPdf` non utilisés
- **Focus**:
  - Markdown rendering
  - Syntax highlighting
  - Image handling

## Pattern: Spread Props Non Utilisés

```typescript
// PROBLÈME: rest capturé mais non utilisé
const [local, rest] = splitProps(props, ['value', 'onChange'])
return <input {...local} /> // rest non utilisé!

// SOLUTION 1: Utiliser rest
return <input {...local} {...rest} />

// SOLUTION 2: Ne pas capturer
const [local] = splitProps(props, ['value', 'onChange'])

// SOLUTION 3: Préfixer avec _
const [local, _rest] = splitProps(props, ['value', 'onChange'])
```

## Pattern: Index Non Utilisé dans For

```typescript
// PROBLÈME
<For each={items()}>{(item, index) => 
  <div>{item.name}</div>
}</For>
// index non utilisé

// SOLUTION 1: Supprimer
<For each={items()}>{(item) => 
  <div>{item.name}</div>
}</For>

// SOLUTION 2: Préfixer
<For each={items()}>{(item, _index) => 
  <div>{item.name}</div>
}</For>
```

## Pattern: Key Prop dans SolidJS

```typescript
// PROBLÈME: SolidJS n'utilise pas key comme React
<div key={index}>{item}</div> // key sur div HTML!

// SOLUTION: Utiliser For avec key function
<For each={items()}>{(item) => 
  <div data-key={item.id}>{item.name}</div>
}</For>

// Ou Index pour arrays stables
<Index each={items()}>{(item, index) => 
  <div>{item().name}</div>
}</Index>
```

## Pattern: Size Prop sur Component

```typescript
// PROBLÈME: size n'est pas une prop HTML standard
<Icon size={16} />
// Error: 'size' does not exist on type 'IntrinsicAttributes'

// SOLUTION: Typer le composant correctement
interface IconProps {
  size?: number;
  class?: string;
}

function Icon(props: IconProps) {
  return <svg width={props.size} height={props.size}>...</svg>
}
```

## Checklist d'Analyse

- [ ] Vérifier les splitProps et rest non utilisés
- [ ] Vérifier les index non utilisés dans For/Index
- [ ] Vérifier les key props (pas supporté nativement)
- [ ] Vérifier les custom props sur HTML elements
- [ ] Vérifier les imports non utilisés
- [ ] Vérifier l'accessibilité (aria-*)
- [ ] Vérifier le forwarding de refs
- [ ] Vérifier les default props

## Rapport Attendu

Pour chaque fichier, documenter:
1. **Props non utilisées** à nettoyer
2. **Erreurs de typage** sur components
3. **Patterns incorrects** SolidJS vs React
4. **Améliorations accessibilité** suggérées
