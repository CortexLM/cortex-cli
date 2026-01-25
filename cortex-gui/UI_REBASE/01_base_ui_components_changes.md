# UI Rebase Summary: Base UI Components

## Overview
Rebased Fabric Desktop button and action bar components to match VS Code's Monaco-style base UI components.

## Files Modified/Created

### 1. `src/components/ui/index.ts`
**Status:** Modified - Added exports for new components

#### New Exports:
- `ButtonBar`
- `ButtonWithDropdown`
- `ButtonWithDescription`
- `ActionBar`
- `ActionViewItem`
- `type ButtonBarProps`
- `type ButtonWithDropdownProps`
- `type ButtonWithDescriptionProps`
- `type ActionBarProps`
- `type ActionViewItemProps`
- `type IButtonStyles`

### 2. `src/components/ui/Button.tsx`
**Status:** Replaced with VS Code-compliant implementation

#### New Components Added:
- `Button` - Primary Monaco-style button with all variants
- `IconButton` - Icon-only button (square)
- `ButtonWithDropdown` - Split button with dropdown menu
- `ButtonWithDescription` - Button with description text
- `ButtonBar` - Button container with navigation
- `ActionBar` - Toolbar container (Monaco pattern)
- `ActionViewItem` - Individual action items within ActionBar

#### Button Variants Implemented:
| Variant | CSS Class | Description |
|---------|-----------|-------------|
| Primary | `.monaco-button` | Default button (bg: #0E639C) |
| Secondary | `.monaco-button.secondary` | Subdued background (#3A3D41) |
| Disabled | `.monaco-button.disabled` | opacity: 0.4, cursor: default |
| Checked | `.monaco-button.checked` | Toggle active state |
| Ghost | `.monaco-button` (transparent) | Transparent background |
| Danger | `.monaco-button` (red) | Error/destructive actions |

#### VS Code Design Tokens Applied:
```typescript
// Button spacing
BUTTON_PADDING = "4px"

// Border radius  
BUTTON_BORDER_RADIUS = "2px"

// Line height
BUTTON_LINE_HEIGHT = "18px"

// Icon size
ICON_SIZE = "16px"

// ActionBar font size
ACTIONBAR_FONT_SIZE = "11px"
```

### 2. `src/styles/button.css`
**Status:** Created new file

#### CSS Variables Added:
```css
--vscode-button-background: #0E639C;
--vscode-button-foreground: #FFFFFF;
--vscode-button-hoverBackground: #006BB3;
--vscode-button-border: transparent;
--vscode-button-separator: rgba(255, 255, 255, 0.4);
--vscode-button-secondaryBackground: #3A3D41;
--vscode-button-secondaryForeground: #FFFFFF;
--vscode-button-secondaryHoverBackground: #4A4D51;
--vscode-disabledForeground: rgba(204, 204, 204, 0.5);
--vscode-focusBorder: #007FD4;
```

#### CSS Classes Implemented:
- `.monaco-button` - Base button class
- `.monaco-text-button` - Text-based button (width: 100%)
- `.monaco-button.secondary` - Secondary variant
- `.monaco-button.disabled` - Disabled state
- `.monaco-button.checked` - Toggle checked state
- `.monaco-text-button-with-short-label` - Button with short/long label
- `.monaco-button-dropdown` - Split button container
- `.monaco-button-dropdown-separator` - Separator element
- `.monaco-dropdown-button` - Dropdown trigger
- `.monaco-description-button` - Button with description
- `.monaco-button-description` - Description text
- `.monaco-icon-button` - Icon button
- `.monaco-button-bar` - Button group container
- `.monaco-action-bar` - ActionBar container
- `.monaco-action-bar.vertical` - Vertical orientation
- `.actions-container` - Inner list container
- `.action-item` - Action wrapper
- `.action-label` - Action label/button
- `.action-label.separator` - Separator element

### 3. `src/styles/index.css`
**Status:** Modified

#### Changes:
- Added import for `button.css`: `@import "./button.css";`

## State Implementations

### Hover State
- Background color change via `mouseover`/`mouseout` events
- Uses `buttonHoverBackground` CSS variable
- No CSS transition (instant change per VS Code spec)

### Focus State  
- Focus via `focus-visible` pseudo-class
- Outline: `1px solid var(--vscode-focusBorder)`
- Outline offset: `2px` (buttons), `-1px` (dropdown button)

### Disabled State
- `opacity: 0.4`
- `cursor: default`
- `pointer-events: none` (optional)
- `aria-disabled: true`

### Checked/Active State
- `.checked` class added
- `aria-checked` attribute set
- Background highlight applied

## ActionBar Specifications

### Layout
```css
.monaco-action-bar {
  white-space: nowrap;
  height: 100%;
}

.actions-container {
  display: flex;
  align-items: center;
  font-size: 11px;
}
```

### Spacing
| Property | Value |
|----------|-------|
| Action Label Padding | 3px |
| Separator Margin | 5px 4px |
| Icon Size | 16x16px |
| Select Min Width | 60px |
| Select Max Width | 170px |

### Orientations
- Horizontal (default): Left/Right arrow navigation
- Vertical: Up/Down arrow navigation

## ARIA Accessibility

### Button Attributes
- `role="button"`
- `tabIndex={0}` (or `-1` when disabled)
- `aria-disabled={true/false}`
- `aria-checked={true/false}` (for toggles)
- `aria-haspopup={true}` (for dropdowns)
- `aria-expanded={true/false}` (for dropdowns)

### ActionBar Attributes
- `role="toolbar"` (or `"tablist"`, `"presentation"`)
- `aria-label` for screen readers

### ActionViewItem Attributes
- `role="button"` / `"menuitem"` / `"tab"` / `"checkbox"`
- `aria-selected` (for tabs)
- `aria-checked` (for checkboxes)

## Breaking Changes

1. **Button height changes:**
   - sm: 28px → 24px
   - md: 32px → 28px  
   - lg: 40px → 32px

2. **Border radius:** 4px → 2px

3. **New CSS class names:** Components now use Monaco-style class names (`monaco-button`, etc.)

4. **New components:** `ButtonWithDropdown`, `ButtonWithDescription`, `ActionBar`, `ActionViewItem`

## Migration Notes

The existing `Button`, `IconButton`, and `ButtonGroup` components maintain backwards compatibility. The new components can be used alongside existing code:

```tsx
// Old usage (still works)
<Button variant="primary" size="md">Submit</Button>

// New VS Code-style usage
<Button variant="primary" size="md">Submit</Button>

// New dropdown button
<ButtonWithDropdown 
  primaryAction={{ label: "Run", onClick: run }}
  dropdownActions={[
    { label: "Debug", onClick: debug }
  ]}
/>

// New ActionBar
<ActionBar ariaLabel="Editor Actions">
  <ActionViewItem icon={<SaveIcon />} title="Save" onClick={save} />
  <ActionViewItem separator />
  <ActionViewItem icon={<UndoIcon />} title="Undo" onClick={undo} />
</ActionBar>
```
