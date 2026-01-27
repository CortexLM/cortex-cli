# Settings UI Rebase Summary

**Date**: 2025-12-26
**Source Spec**: `vscode/UI_ANALYSIS/19_settings_preferences_ui.md`
**Target**: Cortex Desktop Settings UI

---

## Files Modified

### 1. `src/styles/settings.css` (CREATED)
New CSS file with VS Code specifications including:
- CSS custom properties for VS Code theme variables
- Settings editor container with max-width: 1200px centered layout
- 24px horizontal padding throughout
- Modified indicator: 2px solid left border, 6px width, positioned at left: 5px
- Boolean controls: 18x18px checkboxes with 3px border-radius
- Dropdown selects: 26px height, 320px width
- Text inputs: 420px width, 200px min-width for numbers
- Group title hierarchy: 26px/22px/18px for levels 1/2/3
- Toolbar icons hidden (opacity: 0) until hover/focus with 300ms transition
- Keybindings editor specific styles with table layout and alternating row colors
- List/array control styles with hidden action bars until hover
- Validation message styling
- Responsive narrow-width mode support
- High contrast theme support

### 2. `src/styles/index.css` (MODIFIED)
- Added import for `settings.css`

### 3. `src/components/SettingsDialog.tsx` (MODIFIED)
- Applied `settings-editor` class to main container
- Set max-width to 1200px (VS Code spec)
- Updated header with 24px horizontal padding, 11px top padding
- Updated content area with 24px horizontal padding and max-width: 1200px centered

### 4. `src/components/settings/EditorSettingsPanel.tsx` (MODIFIED)
- Updated `SettingRowWithOverride` component:
  - Uses `setting-item-contents` class with `is-configured` classList for modified state
  - Added `setting-item-modified-indicator` div for VS Code-style 2px left border
  - Padding: 12px 14px 18px (VS Code spec)
  - Setting labels use font-weight: 600, font-size: 13px
  - Reset button uses `setting-toolbar-container` with 300ms opacity transition
- Updated font family select to use width: 320px, height: 26px

### 5. `src/components/settings/FormComponents.tsx` (MODIFIED)
- **SectionHeader**: Now supports `level` prop (1/2/3) for VS Code title hierarchy:
  - Level 1: 26px font-size, 16px margin-bottom
  - Level 2: 22px font-size, 12px margin-bottom
  - Level 3: 18px font-size, 8px margin-bottom (default)
  - All levels: font-weight: 600, line-height: 1.3
- **Checkbox**: Updated to VS Code specifications:
  - Dimensions: 18x18px
  - Border-radius: 3px
  - Margin-right: 9px
  - Uses `setting-value-checkbox` class with `checked` state class
  - Checkbox icon: 12x12px

### 6. `src/components/settings/KeymapEditor.tsx` (MODIFIED)
- Main container uses `keybindings-editor` class with padding: 11px 0px 0px 27px
- Header uses `keybindings-header` class with padding: 0px 10px 11px 0
- Search actions container uses `keybindings-search-actions-container` class
- Table container uses `keybindings-table-container` class
- Table header uses `keybindings-table-header` class with background color and padding-left: 10px
- Table rows:
  - Use `keybindings-table-row` class with `group` for hover state
  - Alternating row background: `rgba(130, 130, 130, 0.04)` for odd rows
  - `data-parity` attribute for odd/even styling
  - Padding-left: 10px
- Actions:
  - Wrapped in `row-actions` and `action-bar` containers
  - Hidden by default (opacity: 0)
  - Visible on group hover with 300ms transition
  - Button dimensions: width: 16px, height: 20px, padding: 2px
- Keybinding display:
  - Uses `keybinding-code` class
  - Font: SF Mono/Fira Code/Consolas at 90% size
  - Strong variant: padding 1px 4px, background rgba(128,128,128,0.17), border-radius 4px

---

## VS Code Specifications Applied

| Specification | Value | Status |
|--------------|-------|--------|
| Max-width container | 1200px centered | ✅ |
| Horizontal padding | 24px | ✅ |
| Modified indicator | 2px solid left border, 6px width, left: 5px | ✅ |
| Checkbox dimensions | 18x18px, 3px border-radius | ✅ |
| Dropdown height | 26px | ✅ |
| Dropdown width | 320px | ✅ |
| Text input width | 420px | ✅ |
| Number input min-width | 200px | ✅ |
| Group title level 1 | 26px | ✅ |
| Group title level 2 | 22px | ✅ |
| Group title level 3 | 18px | ✅ |
| Toolbar icon transition | 300ms opacity | ✅ |
| Setting item padding | 12px 14px 18px | ✅ |
| Keybindings editor padding | 11px 0px 0px 27px | ✅ |
| Keybindings header padding | 0px 10px 11px 0 | ✅ |
| Keybindings table header padding-left | 10px | ✅ |
| Keybindings row padding-left | 10px | ✅ |
| Action button dimensions | 16px x 20px, 2px padding | ✅ |
| Alternating row background | rgba(130, 130, 130, 0.04) | ✅ |

---

## CSS Custom Properties Added

```css
--vscode-settings-headerForeground
--vscode-settings-headerBorder
--vscode-settings-modifiedItemIndicator
--vscode-settings-focusedRowBackground
--vscode-settings-rowHoverBackground
--vscode-settings-focusedRowBorder
--vscode-settings-checkboxBackground
--vscode-settings-checkboxForeground
--vscode-settings-checkboxBorder
--vscode-keybindingTable-rowsBackground
--vscode-keybindingTable-headerBackground
```

---

## Notes

- All styles follow VS Code's settingsEditor2.css, settingsWidgets.css, and keybindingsEditor.css specifications
- Responsive narrow-width mode hides TOC and adjusts padding
- High contrast theme support included
- Motion preferences respected (300ms transition only when `prefers-reduced-motion: no-preference`)
