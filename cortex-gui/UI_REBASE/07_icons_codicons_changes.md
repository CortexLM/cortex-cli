# Icons & Codicons System - Implementation Summary

## Overview
Rebased Cortex Desktop icon system to match VS Code codicons specifications.

## Files Created/Modified

### Created: `src/styles/codicons.css`
New comprehensive icon system stylesheet implementing VS Code codicons patterns.

### Modified: `src/styles/index.css`
Added import for codicons.css:
```css
@import "./codicons.css";
```

---

## Implemented Features

### 1. Codicon Font Integration (16px Base)
```css
.codicon[class*='codicon-'] {
  font: normal normal normal 16px/1 codicon, "Segoe Fluent Icons", "Segoe MDL2 Assets", system-ui;
  display: inline-block;
  text-decoration: none;
  text-rendering: auto;
  text-align: center;
  text-transform: none;
  -webkit-font-smoothing: antialiased;
  -moz-osx-font-smoothing: grayscale;
  user-select: none;
}
```

### 2. Spin Animation (steps(30), 1.5s Duration)
```css
@keyframes codicon-spin {
  100% {
    transform: rotate(360deg);
  }
}

.codicon-sync.codicon-modifier-spin,
.codicon-loading.codicon-modifier-spin,
.codicon-gear.codicon-modifier-spin,
.codicon-notebook-state-executing.codicon-modifier-spin {
  animation: codicon-spin 1.5s steps(30) infinite;
}
```
- Uses `steps(30)` for CPU-efficient throttled FPS animation
- Applied via `icon~spin` modifier syntax

### 3. Icon Sizing Conventions
| Class | Size | Usage |
|-------|------|-------|
| `.codicon-sm` | 12px | Small icons |
| `.codicon-md` | 16px | Base/default icons |
| `.codicon-lg` | 20px | Large icons |
| `.codicon-xl` | 24px | Extra large icons |
| `.codicon-action` | 16px × 16px | Action bar icons |

### 4. Icon Coloring & Theming (CSS Variables)

#### Severity Icons
```css
--cortex-problemsErrorIcon-foreground: #ef7177;
--cortex-problemsWarningIcon-foreground: #feb454;
--cortex-problemsInfoIcon-foreground: #5ac1fe;
```

#### Interactive States
```css
--cortex-icon-quickInputList-focusBackground: rgba(255, 255, 255, 0.1);
--cortex-icon-quickInputList-focusForeground: #bfbdb6;
--cortex-icon-toolbar-hoverBackground: rgba(255, 255, 255, 0.06);
--cortex-icon-list-hoverForeground: #bfbdb6;
```

### 5. Symbol Icons Color Coding
Full color palette for language/code symbols:

| Symbol Type | Color (Dark Theme) |
|-------------|-------------------|
| Class | `#EE9D28` (orange) |
| Constructor | `#B180D7` (purple) |
| Enum | `#EE9D28` (orange) |
| Enum Member | `#75BEFF` (blue) |
| Event | `#EE9D28` (orange) |
| Field | `#75BEFF` (blue) |
| Function | `#B180D7` (purple) |
| Interface | `#75BEFF` (blue) |
| Method | `#B180D7` (purple) |
| Variable | `#75BEFF` (blue) |
| Others | `#bfbdb6` (foreground) |

CSS Classes: `.symbol-icon-class`, `.symbol-icon-method`, `.symbol-icon-function`, etc.

### 6. IconLabel Component Patterns

#### DOM Structure
```
.cortex-icon-label
├── .cortex-icon-label-iconpath (optional)
└── .cortex-icon-label-container
    ├── .cortex-icon-name-container
    │   └── .label-name
    │       └── .label-separator (for multi-part labels)
    ├── .cortex-icon-suffix-container (optional)
    │   └── .label-suffix
    └── .cortex-icon-description-container (optional)
        └── .label-description
```

#### Typography Modifiers
- `.bold` - Bold text
- `.italic` - Italic text  
- `.strikethrough` - Strikethrough text
- `.deprecated` - Strikethrough with 0.66 opacity

#### Key Dimensions
- Icon: 16px × 22px with 6px right padding
- Description: 0.9em font-size, 0.7 opacity
- Separator: 2px horizontal margin, 0.5 opacity

---

## Additional Components Implemented

### Icon Modifiers
- `.codicon-modifier-disabled` - 0.4 opacity
- `.codicon-modifier-spin` - Spinning animation

### Icon Select Box
Grid-based icon picker with:
- 36px × 36px icon containers
- 20px icon font-size
- Hover and focus states
- Scrollable icons grid

### Action Icons
- 22px × 22px container
- Hover/active/focus states
- VS Code focus ring (1px solid #007FD4)

### Tree Item Icons
- 16px × 16px standard icons
- 12px × 12px chevrons with rotation transition
- Loading spinner support

### Inline Icon Rendering
Support for `$(icon-name)` syntax in text via `.inline-codicon` class

---

## CSS Variables Added

### Severity Colors
- `--cortex-problemsErrorIcon-foreground`
- `--cortex-problemsWarningIcon-foreground`
- `--cortex-problemsInfoIcon-foreground`

### Symbol Colors (32 total)
- `--cortex-symbolIcon-arrayForeground`
- `--cortex-symbolIcon-classForeground`
- `--cortex-symbolIcon-functionForeground`
- ... (and 29 more symbol types)

### Interactive States
- `--cortex-icon-quickInputList-focusBackground`
- `--cortex-icon-quickInputList-focusForeground`
- `--cortex-icon-toolbar-hoverBackground`
- `--cortex-icon-list-hoverForeground`

---

## Usage Examples

### Basic Codicon
```html
<span class="codicon codicon-file"></span>
```

### Spinning Loading Icon
```html
<span class="codicon codicon-loading codicon-modifier-spin"></span>
```

### Symbol with Color
```html
<span class="codicon codicon-symbol-class symbol-icon-class"></span>
```

### Icon Label
```html
<div class="cortex-icon-label">
  <div class="cortex-icon-label-iconpath">
    <span class="codicon codicon-file"></span>
  </div>
  <div class="cortex-icon-label-container">
    <div class="cortex-icon-name-container">
      <span class="label-name">filename.ts</span>
    </div>
    <div class="cortex-icon-description-container">
      <span class="label-description">/path/to/file</span>
    </div>
  </div>
</div>
```

### Severity Icon
```html
<span class="codicon codicon-error severity-icon-error"></span>
<span class="codicon codicon-warning severity-icon-warning"></span>
<span class="codicon codicon-info severity-icon-info"></span>
```

---

## Notes

### Font Integration
The codicons.css includes placeholder font-face comments. To use actual VS Code codicons:
1. Download `codicon.ttf` from VS Code repository
2. Place in `src/styles/fonts/` directory
3. Uncomment the `@font-face` rule and update path

### Performance Considerations
- `steps(30)` animation reduces CPU usage by limiting animation frames
- `font-display: block` prevents Flash of Invisible Text (FOIT)
- `user-select: none` prevents accidental text selection on icons

### Theme Support
- All colors use CSS variables for easy theming
- Dark theme colors are default
- Light theme support via `.theme-light` class modifier
