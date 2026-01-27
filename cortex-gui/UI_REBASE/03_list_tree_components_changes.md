# List/Tree Components Rebase - Changes Summary

## Overview
Rebased Cortex Desktop list/tree components to match VS Code specifications from the analysis document `vscode/UI_ANALYSIS/03_list_tree_components.md`.

## Files Modified

### 1. `src/styles/tree.css` (NEW)
Created a comprehensive VS Code-compatible list/tree stylesheet with:

#### CSS Variables
```css
--list-row-height: 22px
--tree-indent: 8px
--twistie-width: 16px
--twistie-padding-right: 6px
--indent-guide-left: 16px
```

#### List Selection Colors (VS Code defaults)
```css
--list-focus-background: #7FB0D0
--list-active-selection-background: #094771
--list-inactive-selection-background: #3F3F46
--list-hover-background: #2A2D2E
--list-active-selection-foreground: #FFFFFF
--list-focus-outline: #007FD4
--list-focus-and-selection-outline: #90C2F9
```

#### Tree-specific Colors
```css
--tree-indent-guides-stroke: #a9a9a9
--tree-inactive-indent-guides-stroke: rgba(169, 169, 169, 0.4)
--tree-sticky-scroll-background: var(--background-stronger)
```

#### Components Implemented
- **Monaco List Base Styles**: `.monaco-list`, `.monaco-list-rows`, `.monaco-list-row`
- **Selection States**: `.focused`, `.selected` with active/inactive variants
- **Tree Row Structure**: `.monaco-tl-row`, `.monaco-tl-indent`, `.monaco-tl-twistie`, `.monaco-tl-contents`
- **Twistie Rotation**: Collapsed state with `-90deg` rotation (points right), expanded with `0deg` (points down)
- **Indent Guides**: `.indent-guide` with active state highlighting
- **Virtual Scrolling**: GPU-accelerated positioning with `contain: strict`
- **Sticky Scroll**: `.monaco-tree-sticky-container` with shadow and z-index
- **Drop Targets**: `.drop-target`, `.drop-target-before`, `.drop-target-after`
- **Depth-based Indentation**: `.depth-0` through `.depth-10` classes with 8px per level
- **Outline Panel Styles**: `.outline-tree-row`, `.outline-symbol-name`, `.outline-symbol-detail`, `.outline-symbol-line`
- **Accessibility**: High contrast mode support, ARIA-compatible styles

### 2. `src/styles/index.css`
Added import for tree.css:
```css
@import "./tree.css";
```

### 3. `src/components/FileExplorer.tsx`
The existing implementation already uses compatible classes:
- `file-tree-item` with `--selected`, `--focused`, `--nested` modifiers
- `file-tree-chevron` with `--expanded`, `--hidden` modifiers
- 8px indentation per depth level (`props.item.depth * 8 + 8}px`)
- Proper ARIA attributes (`role="treeitem"`, `aria-expanded`, `aria-selected`)

### 4. `src/components/editor/OutlinePanel.tsx`
Updated SymbolNode component:

#### Before
- Used inline styles for selection highlighting
- 16px indentation per depth level (non-standard)
- Swapped icons between expanded/collapsed states (FiChevronDown/FiChevronRight)

#### After
- Uses VS Code `.monaco-list-row` and `.outline-tree-row` classes
- Uses `.selected` and `.focused` classList modifiers
- **8px indentation per depth level** (VS Code standard)
- Single `FiChevronRight` icon with CSS rotation via `.file-tree-chevron--expanded`
- Added proper ARIA attributes:
  - `role="treeitem"`
  - `aria-expanded`
  - `aria-selected`
  - `aria-level`
- Text elements use semantic classes: `.outline-symbol-name`, `.outline-symbol-detail`, `.outline-symbol-line`
- Removed unused `FiChevronDown` import

## Key VS Code Specifications Implemented

### 1. List Selection Highlighting
| State | CSS Classes | Background Color |
|-------|-------------|------------------|
| Focused (list active) | `.monaco-list:focus .focused` | `#7FB0D0` |
| Focused (list inactive) | `.focused` | dotted outline |
| Selected (list active) | `.monaco-list:focus .selected` | `#094771` |
| Selected (list inactive) | `.selected` | `#3F3F46` |
| Focus + Selection | `.selected.focused` | `#094771` + solid outline |
| Hover | `:hover` | `#2A2D2E` |

### 2. Tree Expand/Collapse with Twistie Rotation
- Default (collapsed): Icon points right (0deg)
- `.file-tree-chevron--expanded`: Rotates 90deg to point down
- Transition: `transform 0.1s ease`

### 3. 8px Indentation Per Depth Level
```css
padding-left: calc(depth * 8px + 8px)
```

### 4. Virtual Scrolling Styling
- GPU-accelerated with `transform: translate3d(0px, 0px, 0px)`
- Container uses `contain: strict` for performance
- Rows use absolute positioning with `top` and `height`

### 5. Row Hover/Focus States
- Hover: `background-color: var(--list-hover-background)`
- Focus: `outline: 1px solid var(--list-focus-outline)`
- Active selection: Inverted colors with white foreground

### 6. CSS Variables
All VS Code list/tree design tokens are now available as CSS custom properties for consistent theming.

## Testing Recommendations
1. Verify FileExplorer selection highlighting matches VS Code
2. Test OutlinePanel symbol selection states
3. Confirm twistie rotation animation (expand/collapse)
4. Check 8px indentation alignment at various depth levels
5. Test hover states on both components
6. Verify focus ring visibility with keyboard navigation
