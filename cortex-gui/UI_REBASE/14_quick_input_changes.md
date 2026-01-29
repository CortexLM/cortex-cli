# Quick Input / Command Palette - UI Rebase Summary

## Overview
Rebased Cortex Desktop's CommandPalette and FileFinder components to match VS Code Quick Input specifications.

## Files Modified

### 1. Created: `src/styles/quickinput.css`
New dedicated stylesheet implementing VS Code Quick Input specifications:

#### Container Specifications
- **Width**: 600px max, golden ratio responsive (`min(100vw * 0.62, 600px)`)
- **Z-index**: 2550 (backdrop at 2549)
- **Border-radius**: 6px
- **Shadow**: `0 0 8px 2px` with theme shadow color

#### Input Field
- **Font size**: 13px
- **Padding**: 4px 6px
- **Border-radius**: 2px
- **ARIA attributes**: role="textbox", aria-haspopup="menu", aria-autocomplete="list"

#### Results List
- **Line height**: 22px per standard item
- **Item with detail**: 44px (two rows)
- **Max height**: 440px (20 items visible)
- **Separator items**: 30px height

#### Keybinding Labels (VS Code exact specs)
- **Border-radius**: 3px
- **Font size**: 11px
- **Padding**: 3px 5px
- **Min width**: 12px
- **Theme-specific styling**: Light, dark, high-contrast variants

#### Match Highlighting
- **Font weight**: bold
- **Color (light)**: #0066BF
- **Color (dark)**: #0097fb
- **Color (focused)**: #9DDDFF
- **High contrast dark**: #F38518
- **High contrast light**: #0F4A85

#### Progress Bar / Busy State
- **Height**: 2px
- **Animation duration**: 4s
- **Animation delay**: 800ms before showing
- **Timing function**: linear (or steps(100) for long-running)

#### Theme Integration
CSS variables for all theme-dependent colors:
- `--quick-input-background`
- `--quick-input-foreground`
- `--picker-group-foreground`
- `--picker-group-border`
- `--list-highlight-foreground`
- `--list-focus-highlight-foreground`

### 2. Updated: `src/components/CommandPalette.tsx`

#### Changes Made
1. **Import**: Added `import "@/styles/quickinput.css"`
2. **Highlight function**: Updated to use `.quick-input-highlight` class
3. **Container structure**: Refactored to use VS Code class names:
   - `.quick-input-backdrop`
   - `.quick-input-widget`
   - `.quick-input-header`
   - `.quick-input-filter`
   - `.quick-input-box`
   - `.quick-input-list`
   - `.quick-input-list-row`
   - `.quick-input-list-entry`
4. **Input styling**: Uses `.quick-input-input` class with proper ARIA attributes
5. **Keybinding display**: New `parseShortcut()` function renders proper VS Code-style keybinding labels with `.quick-input-keybinding-key` class
6. **Progress bar**: Added `.quick-input-progress` element
7. **Item height**: Changed from 36px to 22px (VS Code spec)
8. **Removed**: Inline `<style>` block (now in CSS file)

### 3. Updated: `src/components/FileFinder.tsx`

#### Changes Made
1. **Import**: Added `import "@/styles/quickinput.css"`
2. **Highlight function**: Updated to use `.quick-input-highlight` class
3. **Container structure**: Same refactoring as CommandPalette
4. **Progress bar**: Added with busy state classes (`active`, `infinite`, `delayed`)
5. **Separator header**: Uses `.quick-input-list-separator-as-item` for "Recent Files"
6. **Footer keybindings**: Uses `.quick-input-keybinding-key` class for keyboard hints
7. **Item height**: Changed from 36px to 22px (VS Code spec)
8. **Removed**: Animation keyframes (now in CSS file)

## Visual Changes Summary

| Property | Before | After (VS Code) |
|----------|--------|-----------------|
| Container width | 600px fixed | min(62vw, 600px) |
| Container z-index | 100 | 2550 |
| Container radius | 6px | 6px ✓ |
| Input font | 14px | 13px |
| Input padding | various | 4px 6px |
| Input radius | none | 2px |
| Item height | 22-36px | 22px |
| Max list height | 360-400px | 440px |
| Keybinding radius | 4px | 3px |
| Keybinding font | 10-11px | 11px |
| Highlight color | accent-primary | Theme-aware |
| Progress height | N/A | 2px |
| Progress animation | N/A | 4s with 800ms delay |

## Accessibility Improvements
- Proper ARIA roles: `dialog`, `listbox`, `option`
- `aria-haspopup="menu"` on input
- `aria-autocomplete="list"` on input
- `aria-controls` linking input to list
- `aria-selected` on focused options
- Screen reader-friendly count badge positioning

## Theme Support
Full support for:
- Light theme
- Dark theme (default)
- High Contrast Dark
- High Contrast Light

All using VS Code's exact color tokens and specifications.
