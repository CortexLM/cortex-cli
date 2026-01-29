# Debug UI Rebase Summary - VS Code Specification Compliance

## Overview
Rebased Cortex Desktop debug UI components to match VS Code specifications from analysis document `16_debug_ui.md`.

## Files Modified

### 1. `src/styles/debug.css` (Created)
Complete VS Code-compliant stylesheet with:

**40+ Theme-Aware Color Tokens:**
- Debug toolbar: `--debug-toolbar-background`
- Debug icons: `--debug-icon-start-foreground`, `--debug-icon-pause-foreground`, `--debug-icon-stop-foreground`, etc.
- Breakpoint icons: `--debug-icon-breakpoint-foreground`, `--debug-icon-breakpoint-disabled-foreground`, `--debug-icon-breakpoint-unverified-foreground`
- Token expressions: `--debug-token-expression-name`, `--debug-token-expression-value`, `--debug-token-expression-string`, `--debug-token-expression-boolean`, `--debug-token-expression-number`, `--debug-token-expression-error`
- Debug view labels: `--debug-view-state-label-background`, `--debug-view-value-changed-highlight`
- Console colors: `--debug-console-info-foreground`, `--debug-console-warning-foreground`, `--debug-console-error-foreground`
- Editor highlights: `--editor-stackframe-highlight-background`, `--editor-focused-stackframe-highlight-background`

**Theme Support:**
- Light theme overrides
- High Contrast Dark (`hc-dark`)
- High Contrast Light (`hc-light`)

**Animations:**
- Fade-in animation (0.15s) for debug hover widget
- Value change highlight animation (1s) with `debugViewletValueChanged` keyframes
- ANSI blink animations (1s normal, 0.3s rapid)

**ANSI Code Support:**
- Text decorations: bold, italic, underline, double-underline, strike-through, overline
- Combined decorations
- Visibility effects: dim (0.4 opacity), hidden
- Script positioning: subscript, superscript

### 2. `src/components/debugger/DebugToolbar.tsx`
**VS Code Specifications Applied:**
- Height: 28px (fixed)
- Z-index: 2520 (below quick input 2550, above titlebar 2500)
- Icon size: 16px
- Layout: flex with 4px margin-right for actions
- Padding-left: 2px
- Border-radius: 5px
- Drag area (gripper): 20px width, 0.5 opacity, grab cursor
- `-webkit-app-region: no-drag`

**Icon Colors:**
- Continue/Pause: `var(--debug-icon-continue-foreground)` / `var(--debug-icon-pause-foreground)`
- Step over/into/out: `var(--debug-icon-step-over-foreground)`, etc.
- Restart: `var(--debug-icon-restart-foreground)`
- Stop: `var(--debug-icon-stop-foreground)`

**Disabled State:**
- Opacity: 0.65 (VS Code spec)
- Cursor: default

### 3. `src/components/debugger/VariablesView.tsx`
**VS Code Specifications Applied:**
- Font: `var(--monaco-monospace-font)` (monospace)
- Platform-specific font sizes: 11px (macOS), 13px (Windows/Linux)
- Row height: 22px
- Value margin-left: 6px
- Value change animation: 1s with `changed` class

**Expression Display:**
- Display: flex
- Text-overflow: ellipsis
- White-space: pre

**Token Colors (via CSS classes):**
- Name: `var(--debug-token-expression-name)`
- Type: `var(--debug-token-expression-type)`
- String: `.debug-value-string`
- Number: `.debug-value-number`
- Boolean: `.debug-value-boolean`
- Null: `.debug-value-null`
- Function: `.debug-value-function`

### 4. `src/components/debugger/CallStackView.tsx`
**VS Code Specifications Applied:**
- Thread/Session row: display flex, padding-right 12px, align-items center
- Stack frame: overflow hidden, text-overflow ellipsis
- State label: font-size 0.8em, text-transform uppercase, margin 0 10px
- State message badge: border-radius 3px, padding 1px 2px
- Session icon: line-height 22px, margin-right 2px
- File name: margin-right 0.8em
- File path: margin-left 0.8em (non-first)
- Line number badge: padding 4px horizontal

**Stack Frame Icons:**
- Top frame: Yellow arrow (`--debug-icon-breakpoint-current-stackframe-foreground`)
- Other frames: Green arrow with 0.6 opacity (`--debug-icon-breakpoint-stackframe-foreground`)

**Show More Link:**
- Opacity: 0.5
- Text-align: center

### 5. `src/components/debugger/BreakpointsView.tsx`
**5 Breakpoint Types with 4 States Each:**

| Type | Enabled | Disabled | Unverified | Pending |
|------|---------|----------|------------|---------|
| Standard | Red circle | Gray | Gray | Gray + 0.7 opacity |
| Conditional | Orange circle with "?" | Gray | Gray | Gray + 0.7 opacity |
| Function | Red triangle | Gray | Gray | Gray + 0.7 opacity |
| Data | Purple eye | Gray | Gray | Gray + 0.7 opacity |
| Log (Logpoint) | Blue speech bubble | Gray | Gray | Gray + 0.7 opacity |

**VS Code Specifications Applied:**
- List row line-height: 22px
- Breakpoint: display flex, padding-right 0.8em
- Breakpoint icon: 19px × 19px, min-width 19px, flex centered
- Condition/file-path: opacity 0.7, margin-left 0.9em
- Disabled state: opacity 0.65

**Icon Component:**
- Inline SVG implementation for all 5 types
- Color-coded by type and state
- Uses VS Code color tokens

### 6. `src/components/debugger/DebuggerPanel.tsx`
**Changes:**
- Import debug.css stylesheet
- Platform detection for font sizing (`platform-mac`, `platform-windows`, `platform-linux`)
- Added `debug-pane` class to main container
- Platform class applied for CSS targeting

## Verification Checklist

- [x] Debug toolbar: 28px height, z-index 2520
- [x] Icon size: 16px background-size
- [x] Flex layout with 4px margin-right for actions
- [x] Variables view: monospace font, 22px row height
- [x] Value margin: 6px left
- [x] 5 breakpoint types implemented
- [x] 4 states per breakpoint type
- [x] 40+ theme-aware color tokens
- [x] Value change highlight animation (1s)
- [x] Fade-in animation (0.15s)
- [x] Platform fonts: macOS 11px, Windows/Linux 13px
- [x] Disabled state opacity: 0.65
- [x] Theme support: light, dark, HC variants

## Technical Notes

1. **Platform Detection:** Uses `navigator.platform` for runtime detection
2. **CSS Variables:** All colors use CSS custom properties for theming
3. **Animations:** Pure CSS animations, no JavaScript dependencies
4. **Icon Implementation:** Inline SVG for pixel-perfect rendering
5. **Font Stack:** `"SF Mono", "Menlo", "Monaco", "Consolas", "Liberation Mono", "Courier New", monospace`
