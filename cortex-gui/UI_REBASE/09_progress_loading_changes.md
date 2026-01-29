# Progress & Loading States - UI Rebase Summary

## Overview

Rebased Cortex Desktop progress/loading components to match VS Code specifications. This update implements pixel-perfect progress indicators with optimized animations and proper accessibility support.

---

## Files Created

### 1. `src/styles/progress.css`
Complete CSS implementation of VS Code progress animations:

| Feature | Specification | Implementation |
|---------|--------------|----------------|
| Progress bar height | 2px | `.monaco-progress-container { height: 2px }` |
| Infinite animation | 4s cycle | `animation-duration: 4s` |
| GPU optimization | translate3d | `transform: translate3d(0px, 0px, 0px)` |
| Long-running mode | steps(100) after 10s | `.infinite-long-running { animation-timing-function: steps(100) }` |
| Codicon spinner | 1.5s, steps(30) | `animation: codicon-spin 1.5s steps(30) infinite` |
| Ellipsis animation | 1s, steps(4) | `animation: ellipsis steps(4) 1s infinite` |

**Design Tokens Added:**
- `--cortex-progress-background`: #0E70C0
- `--cortex-progress-track`: var(--cortex-surface-raised)
- `--cortex-spinner-duration`: 1.5s
- `--cortex-spinner-steps`: 30
- `--cortex-ellipsis-duration`: 1s
- `--cortex-ellipsis-steps`: 4

---

### 2. `src/components/ui/ProgressBar.tsx`
New SolidJS component library for progress indicators:

#### Components Exported:
| Component | Description | Key Props |
|-----------|-------------|-----------|
| `ProgressBar` | 2px horizontal bar with infinite/discrete modes | `mode`, `value`, `visible`, `showDelay` |
| `InlineProgress` | Editor-embedded progress with 500ms show delay | `visible`, `showDelay`, `onCancel` |
| `AnimatedEllipsis` | Streaming/typing indicator (text or dots variant) | `active`, `variant` |
| `LoadingSpinner` | Codicon-style spinner (1.5s, steps(30)) | `size`, `speed`, `disabled` |
| `SyncSpinner` | Sync operation spinner | `size`, `style` |
| `WindowProgress` | Full-width edge progress bar | `visible`, `mode`, `position` |

#### Utility Hook:
```tsx
createScopedProgress(options?) → {
  infinite(): ProgressController,
  discrete(total): ProgressController,
  whilePromise<T>(promise, delay?): Promise<T>
}
```

#### Key Implementation Details:
- **Long-running detection**: Auto-switches to `steps(100)` after 10s
- **Show delay**: Configurable delay (default 0ms, 500ms for inline)
- **ARIA support**: `role="progressbar"`, `aria-valuemin/max/now`
- **GPU acceleration**: Uses `transform` and `will-change`

---

## Files Modified

### 3. `src/components/ActivityIndicator.tsx`
Updated to use VS Code-spec components:

| Before | After |
|--------|-------|
| `FiLoader` with `animate-spin` | `LoadingSpinner` with codicon-spin (steps(30)) |
| Custom indeterminate div | `ProgressBar` component |
| 300ms CSS transition | 4s GPU-optimized animation |

**Changes Made:**
- Imported `LoadingSpinner` and `ProgressBar` from `@/components/ui`
- Replaced all `FiLoader` spinner instances with `LoadingSpinner`
- Replaced `ActivityProgressBar` implementation with `ProgressBar` component
- Added documentation comments referencing VS Code specs

---

### 4. `src/components/ui/index.ts`
Added exports for new progress components:

```tsx
export {
  ProgressBar,
  InlineProgress,
  AnimatedEllipsis,
  LoadingSpinner,
  SyncSpinner,
  WindowProgress,
  createScopedProgress,
  // ... types
} from "./ProgressBar";
```

---

### 5. `src/styles/index.css`
Added import for progress styles:

```css
@import "./progress.css";
```

---

## Animation Specifications

### Progress Bar (Infinite Mode)
```css
@keyframes cortex-progress {
  from { transform: translateX(0%) scaleX(1); }
  50%  { transform: translateX(2500%) scaleX(3); }  /* Expand in middle */
  to   { transform: translateX(4900%) scaleX(1); }
}
```
- **Duration**: 4 seconds
- **Timing**: `linear` (or `steps(100)` for long-running)
- **GPU**: `translate3d(0,0,0)` forces compositing layer

### Codicon Spinner
```css
@keyframes codicon-spin {
  100% { transform: rotate(360deg); }
}
```
- **Duration**: 1.5s (1.25s for testing variant)
- **Timing**: `steps(30)` (~20 FPS for CPU efficiency)

### Animated Ellipsis
```css
@keyframes cortex-ellipsis {
  0%   { content: ""; }
  25%  { content: "."; }
  50%  { content: ".."; }
  75%  { content: "..."; }
}
```
- **Duration**: 1 second
- **Timing**: `steps(4)`

---

## Performance Optimizations

1. **GPU Compositing**: `transform: translate3d()` and `will-change` property
2. **Stepped Animations**: `steps(30)` reduces render cycles from 60fps to ~20fps
3. **Long-running Throttle**: After 10s, switches to `steps(100)` for further reduction
4. **Show Delays**: 500ms default for inline progress prevents flicker

---

## Usage Examples

### Basic Progress Bar
```tsx
<ProgressBar mode="infinite" visible={isLoading} />
<ProgressBar mode="discrete" value={progress} total={100} visible />
```

### Inline Progress (Editor)
```tsx
<InlineProgress 
  visible={isProcessing}
  showDelay={500}
  onCancel={() => cancelOperation()}
  title="Processing..."
/>
```

### Animated Ellipsis (Chat/Streaming)
```tsx
<span>Thinking<AnimatedEllipsis active={isStreaming} /></span>
```

### Scoped Progress (Promise-based)
```tsx
const progress = createScopedProgress({ delay: 150 });

// Infinite mode
const ctrl = progress.infinite();
await doWork();
ctrl.done();

// Promise-based
await progress.whilePromise(fetch('/api/data'), 150);
```

---

## Accessibility

- Progress bars include `role="progressbar"` with ARIA attributes
- Long-running operations can trigger accessibility signals (3s delay)
- Inline progress widgets are clickable with cancel affordance on hover
- Screen reader announcements for progress updates (configurable)

---

## Compliance Summary

| VS Code Spec | Status |
|--------------|--------|
| 2px height horizontal bar | ✅ Implemented |
| 4-second infinite animation | ✅ Implemented |
| GPU-optimized transforms | ✅ `translate3d` + `will-change` |
| Long-running mode (10s → steps(100)) | ✅ Implemented |
| Codicon spinners (1.5s, steps(30)) | ✅ Implemented |
| InlineProgress with 500ms delay | ✅ Implemented |
| Animated ellipsis (1s, steps(4)) | ✅ Implemented |
