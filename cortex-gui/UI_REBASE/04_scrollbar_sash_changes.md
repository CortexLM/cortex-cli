# Scrollbar & Sash Components - UI Rebase Summary

## Overview
Rebased Fabric Desktop scrollbar and sash (resize handle) components to match VS Code specifications from analysis document `04_scrollbar_sash_components.md`.

## Files Modified

### 1. `src/styles/scrollbar.css` (NEW)
Created comprehensive scrollbar and sash stylesheet implementing VS Code specifications.

**CSS Variables Added:**
```css
/* Scrollbar Variables */
--vscode-scrollbar-shadow: rgba(0, 0, 0, 0.35)
--vscode-scrollbar-background: transparent
--vscode-scrollbarSlider-background: rgba(191, 189, 182, 0.3)
--vscode-scrollbarSlider-hoverBackground: rgba(191, 189, 182, 0.5)
--vscode-scrollbarSlider-activeBackground: rgba(191, 189, 182, 0.7)

/* Scrollbar Dimensions */
--vscode-scrollbar-width: 10px
--vscode-scrollbar-height: 10px
--vscode-scrollbar-slider-min-size: 20px

/* Scrollbar Timing */
--vscode-scrollbar-hide-timeout: 500ms
--vscode-scrollbar-reveal-transition: 100ms
--vscode-scrollbar-fade-transition: 800ms

/* Sash Variables */
--vscode-sash-size: 4px
--vscode-sash-hover-size: 4px
--vscode-sash-hoverBorder: var(--fabric-accent, #5ac1fe)
--vscode-sash-hover-delay: 300ms
--vscode-sash-transition: 100ms
```

**Features Implemented:**
- Custom scrollbar: 10px width/height, 20px minimum slider
- Auto-hide scrollbar with transitions (500ms hide timeout, 100ms reveal, 800ms fade)
- Scroll shadow effects (top/left inset shadows)
- Sash 4px hit area with `::before` hover indicator
- 100ms transition on hover (with `prefers-reduced-motion` support)
- Corner drag handles: 8x8px with z-index 100
- SplitView and GridView styling classes
- Platform-specific cursor styles (macOS col-resize/row-resize)

### 2. `src/components/ResizeHandle.tsx` (MODIFIED)
Updated to implement VS Code sash specifications.

**Changes:**
- Added `SashState` enum matching VS Code:
  - `Disabled = 0` - No interaction
  - `AtMinimum = 1` - Can only grow
  - `AtMaximum = 2` - Can only shrink  
  - `Enabled = 3` - Full bidirectional

- New props:
  - `state?: SashState` - Cursor indication based on constraint state
  - `orthogonalStartHandle?: boolean` - Corner handle at start
  - `orthogonalEndHandle?: boolean` - Corner handle at end
  - `onCornerDrag?: (corner, deltaX, deltaY) => void` - Corner drag callback

- Implemented VS Code hover behavior:
  - 300ms hover delay before showing indicator
  - `::before` pseudo-element for visual indicator
  - Platform-aware cursor styles (ew-resize vs col-resize)
  - Constraint-aware cursors (e-resize at minimum, w-resize at maximum)

- CSS class structure:
  - `resize-handle--horizontal` / `resize-handle--vertical`
  - `resize-handle--hover` / `resize-handle--active` / `resize-handle--dragging`
  - `resize-handle--disabled`
  - `mac` (platform-specific)

### 3. `src/components/PanelGroup.tsx` (MODIFIED)
Updated exports to include new types.

**Changes:**
- Added `SashState` to exports
- Added `ResizeHandleProps` type export

### 4. `src/styles/index.css` (MODIFIED)
Added import for scrollbar.css.

```css
@import "./scrollbar.css";
```

## VS Code Specifications Implemented

| Feature | Specification | Status |
|---------|---------------|--------|
| Scrollbar width | 10px | ✅ |
| Scrollbar height | 10px | ✅ |
| Minimum slider size | 20px | ✅ |
| Auto-hide timeout | 500ms | ✅ |
| Reveal transition | 100ms linear | ✅ |
| Fade transition | 800ms linear | ✅ |
| Sash size | 4px | ✅ |
| Sash hover size | 4px | ✅ |
| Sash hover delay | 300ms | ✅ |
| Sash transition | 100ms ease-out | ✅ |
| Corner handles | 8x8px | ✅ |
| Corner z-index | 100 | ✅ |
| `::before` hover indicator | Centered | ✅ |
| Platform cursors | macOS col-resize | ✅ |
| Constraint cursors | e-resize/w-resize | ✅ |

## Usage Examples

### Scrollbar Auto-hide
```html
<div class="scrollbar-auto-hide">
  <!-- Content with auto-hiding scrollbars -->
</div>
```

### VS Code Style Scrollbar
```html
<div class="scrollbar-vscode">
  <!-- Content with VS Code style scrollbars -->
</div>
```

### Sash (Monaco style)
```html
<div class="monaco-sash vertical hover">
  <div class="orthogonal-drag-handle start"></div>
  <div class="orthogonal-drag-handle end"></div>
</div>
```

### ResizeHandle Component
```tsx
<ResizeHandle
  direction="horizontal"
  state={SashState.Enabled}
  orthogonalStartHandle={true}
  orthogonalEndHandle={true}
  onResize={(delta) => handleResize(delta)}
/>
```

## Accessibility
- Added `prefers-reduced-motion` support to disable animations
- Touch-action: none for proper touch handling
- Pointer-events properly managed for hit areas
