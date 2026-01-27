# Terminal UI Rebase Summary

**Date:** 2025-12-26  
**Source:** VS Code Terminal UI Analysis (`15_terminal_ui.md`)  
**Target:** Cortex Desktop Terminal Components

---

## Files Modified

### 1. `src/styles/terminal.css` (NEW)
Created comprehensive CSS file with all VS Code terminal specifications:

#### CSS Custom Properties (30+)
- **Terminal Background Colors:** `--vscode-terminal-background`, `--vscode-terminal-foreground`, `--vscode-terminal-selectionBackground`
- **Border & UI Colors:** `--vscode-terminal-border`, `--vscode-terminal-tab-activeBorder`, `--vscode-terminal-dropBackground`, `--vscode-terminal-hoverHighlightBackground`
- **Command Decoration Colors:** `--vscode-terminalCommandDecoration-successBackground`, `--vscode-terminalCommandDecoration-errorBackground`, `--vscode-terminalCommandDecoration-defaultBackground`
- **Quick Fix Colors:** `--vscode-editorLightBulb-foreground`, `--vscode-editorLightBulbAutoFix-foreground`
- **Sticky Scroll Colors:** `--vscode-terminalStickyScroll-background`, `--vscode-terminalStickyScroll-border`, `--vscode-terminalStickyScrollHover-background`
- **Symbol Icon Colors:** 9 color tokens for aliases, flags, methods, arguments, options, files, folders, etc.
- **Inline Chat Colors:** `--vscode-inlineChat-background`, `--vscode-inlineChatInput-background`, `--vscode-button-background`
- **Scrollbar Colors:** `--vscode-scrollbar-shadow`, `--vscode-scrollbarSlider-background`, `--vscode-scrollbarSlider-hoverBackground`, `--vscode-scrollbarSlider-activeBackground`
- **High Contrast:** `--vscode-contrastActiveBorder`, `--vscode-contrastBorder`, `--vscode-focusBorder`
- **Dimension Tokens:** Gutter padding (20px), viewport offset (14px), env var info size (28px), tab heights (22px), etc.

#### Z-Index Architecture (20 Layers, 0-100)
| Layer | Z-Index | Element |
|-------|---------|---------|
| Inline Chat | 100 | `.terminal-z-inline-chat` |
| Drop Overlay | 34 | `.terminal-z-drop-overlay` |
| Find Widget | 33 | `.terminal-z-find-part-wrapper` |
| Hover Target | 33 | `.terminal-z-hover-target` |
| Sticky Scroll | 32 | `.terminal-z-sticky-scroll` |
| Focus Border HC | 32 | `.terminal-z-focus-border-hc` |
| xterm-screen | 31 | `.terminal-z-xterm-screen` |
| Viewport | 30 | `.terminal-z-viewport` |
| Scrollbar | 11 | `.terminal-z-scrollbar` |
| Quick Fix | 7 | `.terminal-z-quick-fix` |
| Decorations | 6 | `.terminal-z-decorations` |
| Helpers | 5 | `.terminal-z-helpers` |
| Composition | 1 | `.terminal-z-composition` |

#### Gutter System (20px)
```css
.xterm {
  padding-left: var(--terminal-gutter-padding); /* 20px */
}

.xterm .xterm-scrollable-element {
  margin-left: calc(-1 * var(--terminal-gutter-padding));
  padding-left: var(--terminal-gutter-padding);
}
```

#### Cursor States (5 Distinct)
1. **Text cursor** (default): `cursor: text`
2. **Default cursor** (mouse events enabled): `cursor: default`
3. **Pointer cursor** (links): `cursor: pointer !important`
4. **Crosshair cursor** (column select): `cursor: crosshair`
5. **macOS Retina cursor** (dark themes): Custom image-set with 1x and 2x variants, hotspot 5 8

#### 3s Linear Infinite Gradient Animation
```css
@property --inline-chat-frame-progress {
  syntax: '<percentage>';
  initial-value: 0%;
  inherits: false;
}

@keyframes terminal-inline-chat-shift {
  0%   { --inline-chat-frame-progress: 0%; }
  50%  { --inline-chat-frame-progress: 100%; }
  100% { --inline-chat-frame-progress: 0%; }
}

.terminal-inline-chat.busy .inline-chat {
  animation: terminal-inline-chat-shift 3s linear infinite;
}
```

#### High Contrast Mode
- Focus borders with `--vscode-contrastActiveBorder`
- Solid outline styles for find decorations
- Z-index 32 for accessibility

---

### 2. `src/components/TerminalPanel.tsx`

**Changes:**
- Added import for `@/styles/terminal.css`
- Applied `cortex-terminal-panel` and `terminal-outer-container` classes to main container
- Updated background to use `--vscode-terminal-background` with fallback
- Updated border to use `--vscode-terminal-border` with fallback
- Added `terminal-wrapper` class to content area
- Replaced inline `<style>` block with VS Code-compliant styles including:
  - 20px gutter system with negative margin
  - 5 cursor states
  - Scrollbar fade animations (100ms visible, 800ms fade)
  - Text decoration classes (5 underline styles, overline, strikethrough)
  - High contrast focus border at z-index 32
  - Find active result decoration at z-index 7

---

### 3. `src/components/TerminalCard.tsx`

**Changes:**
- Added import for `@/styles/terminal.css`
- Added `terminal-tabs-entry` class to card container
- Updated status colors to use VS Code command decoration tokens:
  - Running: `--vscode-terminalCommandDecoration-successBackground`
  - Exited: `--vscode-terminalCommandDecoration-defaultBackground`
  - Error: `--vscode-terminalCommandDecoration-errorBackground`
- Updated background to use `--vscode-terminal-background`
- Updated border to use `--vscode-terminal-border`

---

### 4. `src/components/TerminalFind.tsx`

**Changes:**
- Added import for `@/styles/terminal.css`
- Added `simple-find-part-wrapper` and `cortex-terminal-find` classes
- Added `result-count` class conditionally when matches found
- Set z-index to 33 (VS Code find widget z-index)
- Updated background to use `--vscode-inlineChat-background` with fallback

---

### 5. `src/components/TerminalSuggest.tsx`

**Changes:**
- Added import for `@/styles/terminal.css`
- Added `terminal-hover-target` and `cortex-terminal-suggest` classes
- Set z-index to 33 (VS Code terminal-hover-target z-index)
- Updated background to use `--vscode-inlineChat-background` with fallback
- Updated border to use `--vscode-terminal-border` with fallback

---

## Implementation Summary

| Requirement | Status |
|-------------|--------|
| Z-index architecture (20 layers, 0-100) | ✅ Implemented |
| Gutter system: 20px left padding with negative margin | ✅ Implemented |
| Cursor: 5 distinct states including macOS retina | ✅ Implemented |
| 30+ CSS custom properties with cascading fallbacks | ✅ Implemented (35+ properties) |
| 3s linear infinite gradient animation for chat busy state | ✅ Implemented |
| High contrast: focus borders and solid outlines | ✅ Implemented |

---

## Additional Features Included

- Drop overlay with 70ms ease-out transitions
- Scrollbar visibility states with 100ms/800ms fade animations
- Text decoration classes (5 underline styles + overline + strikethrough)
- Command decoration styling with success/error/default states
- Sticky scroll component with context-aware backgrounds
- Quick fix decorations with lightbulb styling
- Inline chat widget with busy state animation
- Split view borders for horizontal/vertical splits
- Range highlight with focus border
- Accessibility features (live region, helper textarea)
- IME composition view

---

## Files Created/Modified

| File | Action |
|------|--------|
| `src/styles/terminal.css` | Created (new file) |
| `src/components/TerminalPanel.tsx` | Modified |
| `src/components/TerminalCard.tsx` | Modified |
| `src/components/TerminalFind.tsx` | Modified |
| `src/components/TerminalSuggest.tsx` | Modified |
