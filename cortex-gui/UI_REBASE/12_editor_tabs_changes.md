# Editor Tabs & Groups - UI Rebase Changes

## Summary
Rebased Fabric Desktop editor tabs and breadcrumbs components to match VS Code specifications from `C:\Users\mathi\Documents\orion\vscode\UI_ANALYSIS\12_editor_tabs_groups.md`.

## Files Modified

### 1. `src/components/editor/TabBar.tsx`

#### Tab States Implementation
- **Active/Inactive states**: Added proper VS Code color variables (`--tab-active-background`, `--tab-inactive-background`, etc.)
- **Dirty state**: Shows modified indicator (8px circle) and optional 2px border-top
- **Sticky tabs**: 
  - Compact mode: 38px × 38px fixed dimensions (z-index: 8)
  - Shrink mode: 80px fixed width (z-index: 8)
- **Unfocused group**: Reduced opacity (0.5) for tab actions

#### Tab Sizing Modes
- **Fit mode**: 120px default width, `min-width: fit-content`, `flex-shrink: 0`
- **Shrink mode**: 80px min-width, `flex-basis: 0`, `flex-grow: 1`
- **Fixed mode**: Configurable via CSS variables (`--tab-sizing-fixed-min-width: 50px`, `--tab-sizing-fixed-max-width: 160px`)

#### Tab Actions/Close Buttons
- **Container width**: 28px
- **Icon size**: 16px × 16px with 2px padding
- **Visibility states**:
  - Hidden by default (opacity: 0)
  - Visible on: hover, active, dirty, sticky tabs
  - Active group: opacity 1
  - Inactive group: opacity 0.5

#### Tab Borders
- **Border top**: 1px height, z-index: 6 (for active/selected tabs)
- **Border bottom**: 1px height, z-index: 10 (for active tabs)
- **Dirty border top**: 2px height, z-index: 6, `--tab-dirty-border-top-color`

#### Overflow Handling
- **Gradient fade**: 5px width linear gradient for shrink/fixed modes
- **Scrollbar hiding**: `scrollbar-width: none` (Firefox), `::-webkit-scrollbar { display: none }` (Chrome/Safari)

#### Drag and Drop
- **Drop overlay**: z-index: 10000
- **Drop indicators**: 
  - Standard: 1px border
  - Edge positions (first/last tab): 2px border
  - z-index: 11
- **Position detection**: Determines left/right based on mouse position relative to tab center

#### Animations
- **Transitions**: 70-150ms ease-out
  - Background color: 150ms
  - Opacity: 150ms (100ms for tab actions)
  - Drop overlay move: 70ms for position, 150ms for opacity

#### New Props Added
```typescript
interface TabBarProps {
  // ... existing props
  isGroupFocused?: boolean;
  sizingMode?: TabSizingMode;  // "fit" | "shrink" | "fixed"
  showDirtyBorderTop?: boolean;
  showBorderBottom?: boolean;
  pinnedTabs?: string[];  // IDs of pinned tabs
  stickyMode?: TabStickyMode;  // "normal" | "compact" | "shrink"
}
```

---

### 2. `src/components/editor/Breadcrumbs.tsx`

#### Height Specifications
- **Breadcrumbs below tabs**: 22px height (VS Code standard)
- **Line-height**: 22px for all breadcrumb items

#### Separator Styling
- **Width**: 16px
- **Height**: 22px
- **Font size**: 0.9em
- **Character**: `/` (forward slash)

#### Breadcrumb Items
- **Max width**: 80%
- **Height**: 22px
- **Line-height**: 22px
- **Font size**: 12px for labels
- **Last item**: 8px right padding

#### Icon Styling
- **Outline element icon**: 3px right padding
- **Height**: 22px
- **Line-height**: 22px

#### Picker Dropdown
- **Input area height**: 36px (with 5px 9px padding)
- **Tree area**: `calc(100% - 36px)`
- **Picker item line-height**: 22px

#### CSS Classes Added
- `breadcrumbs-below-tabs`
- `breadcrumbs-control`
- `monaco-breadcrumb-item`
- `monaco-breadcrumb-separator`
- `monaco-icon-label`
- `monaco-breadcrumbs-picker`
- `highlighting-tree-input`
- `highlighting-tree-content`
- `picker-item`
- `outline-element-icon`

---

### 3. `src/styles/tabs.css` (New File)

#### CSS Custom Properties
```css
:root {
  /* Tab Height */
  --editor-group-tab-height: 35px;
  
  /* Tab Sizing */
  --tab-sizing-fixed-min-width: 50px;
  --tab-sizing-fixed-max-width: 160px;
  --tab-sizing-current-width: 120px;
  
  /* Tab Colors */
  --tab-active-background: var(--surface-raised);
  --tab-inactive-background: var(--background-base);
  --tab-border-top-color: var(--accent-primary);
  --tab-border-bottom-color: var(--accent-primary);
  --tab-dirty-border-top-color: var(--status-modified);
  
  /* Drag and Drop */
  --tab-drag-and-drop-border: var(--accent-primary);
}
```

#### Included Styling For
- Tabs container with scrollbar hiding
- Tab sizing modes (fit, shrink, fixed)
- Sticky tab variants (compact: 38px, shrink: 80px)
- Tab states (active, inactive, dirty, unfocused-group)
- Tab actions visibility states
- Tab borders (top, bottom, dirty)
- Overflow gradient fade (5px)
- Drag and drop indicators (1-2px)
- Animation specifications (70-150ms ease-out)
- Breadcrumbs below tabs (22px height)
- Breadcrumbs picker (36px input, 22px items)
- High contrast theme support
- Editor group container states

---

## VS Code Specification Compliance

| Specification | Implementation |
|---------------|----------------|
| Tab height | `var(--editor-group-tab-height, 35px)` |
| Tab left padding | 10px (fit), 5px (shrink/fixed with icon) |
| Sticky compact | 38px × 38px |
| Sticky shrink | 80px width |
| Tab actions width | 28px |
| Tab action icon | 16px × 16px + 2px padding |
| Tab border standard | 1px |
| Tab border dirty | 2px |
| Tab fade gradient | 5px |
| Drop overlay z-index | 10000 |
| Drop border standard | 1px |
| Drop border edges | 2px |
| Breadcrumbs height | 22px |
| Breadcrumbs separator | 16px width |
| Picker input height | 36px |
| Animation timing | 70-150ms ease-out |

---

## Breaking Changes
None - all changes are additive. Existing functionality preserved with new optional props.

## Testing Recommendations
1. Test tab states: active, inactive, dirty, pinned (compact/shrink)
2. Test tab sizing modes: fit, shrink, fixed
3. Test drag and drop with position indicators
4. Test unfocused group opacity
5. Test breadcrumbs height and separator styling
6. Test animations with motion enabled/disabled
7. Test scrollbar hiding in tabs container
