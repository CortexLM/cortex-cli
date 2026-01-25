   

This document outlines a comprehensive strategy to refactor the Orion Desktop application from its current ad-hoc styling approach to a strict, component-driven architecture with a centralized Design System.

---

## 1. Current State Analysis

### Issues Identified:
- **23 separate CSS files** with overlapping styles
- **Mixed styling approaches**: CSS classes, inline styles, Tailwind utilities
- **Inconsistent design tokens**: Multiple naming conventions (`--jb-*`, `--fabric-*`, legacy aliases)
- **Layout coupling**: Layout logic mixed with business components
- **No container queries**: Panels don't adapt to their container size
- **Performance**: Unnecessary re-renders due to non-memoized styles

### Existing Assets (to preserve):
- Good design token foundation in `design-tokens.css`
- 29 UI components in `src/components/ui/`
- JetBrains New UI design language already established

---

## 2. Target Architecture

```
src/
├── design-system/
│   ├── tokens/
│   │   ├── colors.ts          # Semantic color tokens
│   │   ├── spacing.ts         # Spacing scale
│   │   ├── typography.ts      # Font system
│   │   ├── elevation.ts       # Shadows, z-index
│   │   ├── motion.ts          # Animations, transitions
│   │   └── index.ts           # Unified export
│   ├── primitives/
│   │   ├── Box.tsx            # Layout primitive
│   │   ├── Flex.tsx           # Flexbox primitive
│   │   ├── Grid.tsx           # Grid primitive
│   │   ├── Stack.tsx          # Vertical/horizontal stack
│   │   └── Center.tsx         # Centering utility
│   ├── components/
│   │   ├── Button/
│   │   ├── Input/
│   │   ├── Modal/
│   │   └── ... (all atomic components)
│   └── index.ts
├── layout/
│   ├── engine/
│   │   ├── LayoutStore.ts     # Solid store for layout state
│   │   ├── DockingManager.ts  # Docking logic
│   │   ├── SplitManager.ts    # Split view logic
│   │   └── ResizeEngine.ts    # Resize calculations
│   ├── containers/
│   │   ├── Panel.tsx          # Base panel container
│   │   ├── DockablePanel.tsx  # Dockable panel
│   │   ├── SplitView.tsx      # Split view container
│   │   ├── ActivityBar.tsx    # Activity bar
│   │   ├── Sidebar.tsx        # Sidebar container
│   │   ├── EditorArea.tsx     # Editor area
│   │   └── BottomPanel.tsx    # Bottom panel
│   ├── hooks/
│   │   ├── usePanel.ts        # Panel state hook
│   │   ├── useResize.ts       # Resize hook
│   │   ├── useDocking.ts      # Docking hook
│   │   └── useContainerQuery.ts
│   └── index.ts
├── features/                   # Business logic features
│   ├── editor/
│   ├── explorer/
│   ├── terminal/
│   └── ...
└── app/
    ├── App.tsx
    └── Workbench.tsx          # Main layout composition
```

---

## 3. Design System Implementation

### 3.1 Token Architecture

```typescript
// design-system/tokens/colors.ts
export const colors = {
  // Semantic surface colors
  surface: {
    canvas: 'var(--jb-canvas)',
    panel: 'var(--jb-panel)',
    popup: 'var(--jb-popup)',
    modal: 'var(--jb-modal)',
  },
  // Interactive states
  interactive: {
    hover: 'var(--jb-surface-hover)',
    active: 'var(--jb-surface-active)',
    selected: 'var(--jb-surface-selected)',
  },
  // Text hierarchy
  text: {
    primary: 'var(--jb-text-body-color)',
    secondary: 'var(--jb-text-secondary-color)',
    muted: 'var(--jb-text-muted-color)',
    disabled: 'var(--jb-text-disabled)',
  },
  // Semantic colors
  semantic: {
    primary: 'var(--fabric-primary)',
    success: 'var(--fabric-success)',
    warning: 'var(--fabric-warning)',
    error: 'var(--fabric-error)',
  },
} as const;
```

### 3.2 Component Contract

Every component MUST:
1. Accept `style` and `class` props for escape hatches
2. Use design tokens exclusively (no hardcoded colors)
3. Support all interactive states via props
4. Be fully accessible (ARIA, keyboard nav)
5. Use CSS custom properties for theming

---

## 4. Layout Engine Architecture

### 4.1 Layout Store (SolidJS)

```typescript
// layout/engine/LayoutStore.ts
import { createStore, produce } from "solid-js/store";

interface PanelState {
  id: string;
  width: number;
  height: number;
  minWidth: number;
  minHeight: number;
  maxWidth: number;
  maxHeight: number;
  isCollapsed: boolean;
  isMaximized: boolean;
  dockPosition: 'left' | 'right' | 'bottom' | 'floating';
  order: number;
}

interface LayoutState {
  panels: Record<string, PanelState>;
  activePanel: string | null;
  splitRatio: number;
  orientation: 'horizontal' | 'vertical';
}

export const [layoutState, setLayoutState] = createStore<LayoutState>({
  panels: {},
  activePanel: null,
  splitRatio: 0.5,
  orientation: 'horizontal',
});

// Actions
export const layoutActions = {
  resizePanel: (id: string, delta: number, direction: 'width' | 'height') => {
    setLayoutState(produce((state) => {
      const panel = state.panels[id];
      if (panel) {
        const newValue = panel[direction] + delta;
        panel[direction] = Math.max(panel[`min${direction === 'width' ? 'Width' : 'Height'}`], 
                                    Math.min(panel[`max${direction === 'width' ? 'Width' : 'Height'}`], newValue));
      }
    }));
  },
  
  toggleCollapse: (id: string) => {
    setLayoutState(produce((state) => {
      if (state.panels[id]) {
        state.panels[id].isCollapsed = !state.panels[id].isCollapsed;
      }
    }));
  },
  
  setDockPosition: (id: string, position: PanelState['dockPosition']) => {
    setLayoutState(produce((state) => {
      if (state.panels[id]) {
        state.panels[id].dockPosition = position;
      }
    }));
  },
};
```

### 4.2 Container Query Implementation

```typescript
// layout/hooks/useContainerQuery.ts
import { createSignal, onMount, onCleanup, Accessor } from "solid-js";

interface ContainerSize {
  width: number;
  height: number;
}

interface ContainerBreakpoints {
  sm: boolean;  // < 300px
  md: boolean;  // 300-600px
  lg: boolean;  // > 600px
}

export function useContainerQuery(
  ref: Accessor<HTMLElement | undefined>
): { size: Accessor<ContainerSize>; breakpoints: Accessor<ContainerBreakpoints> } {
  const [size, setSize] = createSignal<ContainerSize>({ width: 0, height: 0 });
  
  const breakpoints = () => {
    const { width } = size();
    return {
      sm: width < 300,
      md: width >= 300 && width < 600,
      lg: width >= 600,
    };
  };

  onMount(() => {
    const element = ref();
    if (!element) return;

    const observer = new ResizeObserver((entries) => {
      for (const entry of entries) {
        const { width, height } = entry.contentRect;
        setSize({ width, height });
      }
    });

    observer.observe(element);
    onCleanup(() => observer.disconnect());
  });

  return { size, breakpoints };
}
```

---

## 5. Migration Strategy

### Phase 1: Foundation (Week 1)
- [ ] Create `design-system/tokens/` with all semantic tokens
- [ ] Create layout primitives (Box, Flex, Stack)
- [ ] Set up LayoutStore with panel state management

### Phase 2: Component Upgrade (Week 2-3)
- [ ] Audit all 29 existing UI components
- [ ] Migrate to token-only styles
- [ ] Add container query support
- [ ] Remove all CSS class dependencies

### Phase 3: Layout Engine (Week 3-4)
- [ ] Implement DockingManager
- [ ] Implement SplitManager
- [ ] Create ResizeEngine with 60fps performance
- [ ] Build Panel, DockablePanel, SplitView containers

### Phase 4: View Migration (Week 5-6)
- [ ] Migrate all views to use UI components
- [ ] Remove ad-hoc Tailwind classes
- [ ] Consolidate CSS files (target: 5 files max)

### Phase 5: Polish & Performance (Week 7)
- [ ] Performance audit with Tauri devtools
- [ ] Memory leak detection
- [ ] Animation smoothness verification
- [ ] Final accessibility audit

---

## 6. Performance Guidelines for Tauri

### 6.1 Rendering Optimization
```typescript
// Use requestAnimationFrame for resize operations
function smoothResize(callback: (delta: number) => void) {
  let rafId: number;
  let lastDelta = 0;
  
  return (delta: number) => {
    lastDelta = delta;
    if (rafId) return;
    
    rafId = requestAnimationFrame(() => {
      callback(lastDelta);
      rafId = 0;
    });
  };
}
```

### 6.2 Style Computation
```typescript
// Cache computed styles to avoid recalculation
const styleCache = new Map<string, JSX.CSSProperties>();

function getCachedStyle(key: string, compute: () => JSX.CSSProperties) {
  if (!styleCache.has(key)) {
    styleCache.set(key, compute());
  }
  return styleCache.get(key)!;
}
```

### 6.3 GPU Acceleration
```css
/* Use transform and opacity for animations */
.panel-transition {
  will-change: transform, width;
  transform: translateZ(0);
}
```

---

## 7. Component API Standards

### Button Example (Target State)
```tsx
<Button 
  variant="primary"
  size="md"
  loading={isLoading()}
  disabled={isDisabled()}
  icon={<SaveIcon />}
  onClick={handleSave}
>
  Save Changes
</Button>
```

### Panel Example (Target State)
```tsx
<Panel
  id="explorer"
  title="Explorer"
  icon={<FolderIcon />}
  defaultWidth={280}
  minWidth={200}
  maxWidth={500}
  collapsible
  dockable
  position="left"
>
  <FileExplorer />
</Panel>
```

---

## 8. CSS Consolidation Plan

### Files to KEEP:
- `design-tokens.css` - Centralized tokens
- `base.css` - Resets and document base
- `animations.css` - Keyframe definitions

### Files to MERGE into `components.css`:
- `forms.css` → UI components
- `modal.css` → Modal component
- `menu.css` → Dropdown component
- `tabs.css` → Tabs component

### Files to MERGE into `layout.css`:
- `floating-panels.css`
- `scrollbar.css`

### Files to DEPRECATE (move to components):
- `tree.css` → TreeView component
- `terminal.css` → Terminal component
- `editor.css` → Editor component
- `settings.css` → Settings component
- `debug.css` → Debugger component
- `extensions.css` → Extensions component
- `agent-panel.css` → AgentPanel component
- `notifications.css` → Toast component
- `quickinput.css` → QuickInput component

---

## 9. Success Metrics

1. **CSS Reduction**: From 23 files to 5 files
2. **Component Coverage**: 100% of UI elements use design system components
3. **Performance**: 60fps during resize/dock operations
4. **Accessibility**: WCAG 2.1 AA compliance
5. **Consistency**: Zero ad-hoc Tailwind classes in views
