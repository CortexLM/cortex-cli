# Hover/Tooltip Components Rebase Summary

## Overview
Rebased Fabric Desktop tooltip/hover components to match VS Code specifications documented in `UI_ANALYSIS/08_hover_tooltip_components.md`.

## Files Created

### 1. `src/components/ui/Tooltip.tsx`
Full-featured tooltip component implementing VS Code hover specifications.

**Key Features:**
- SolidJS component with Portal-based rendering
- Smart positioning with auto-flip when overflowing viewport
- Pointer/arrow element with correct positioning
- Alt-key locking mechanism
- Escape key dismissal
- Mouse debounce delay (200ms)
- Focus trap support for accessibility

**Exports:**
- `Tooltip` - Main tooltip component
- `SimpleTooltip` - Convenience wrapper for simple text tooltips
- `createTooltip` - Hook for imperative tooltip control
- `TooltipPosition` - Enum (ABOVE, BELOW, LEFT, RIGHT)
- TypeScript interfaces for all props

### 2. `src/styles/tooltip.css`
Complete CSS implementation matching VS Code design tokens.

**VS Code Specifications Applied:**
| Property | Standard | Compact |
|----------|----------|---------|
| Font size | 13px | 12px |
| Line height | 19px | - |
| Padding | 4px 8px | 2px 8px |
| Border radius | 5px | 5px |
| Max width | 700px | 700px |
| Z-index | 40 (tooltip), 41 (pointer) | - |

**Pointer Specifications:**
- Size: 5x5px rotated square
- Border: 1px solid
- Offset: 3px from edge
- Rotation by direction: top=225°, bottom=45°, left=135°, right=315°

**Animation:**
- Fade-in: 100ms linear
- Supports `prefers-reduced-motion`

## Files Modified

### 1. `src/components/ui/index.ts`
Added exports for new Tooltip components and types.

### 2. `src/styles/index.css`
Added import for `tooltip.css`.

## Implementation Details

### Positioning Algorithm
1. Calculate available space in each direction
2. Check if preferred position fits
3. Auto-flip to opposite direction if insufficient space
4. Handle horizontal overflow with right-aligned mode
5. Clamp to viewport with 2px margin

### Interaction States
1. **Default**: Shows on hover/focus after delay
2. **Locked**: Alt-key pressed, tooltip stays visible
3. **Dismissed**: Escape key closes immediately

### Mouse Behavior
- Show delay: Configurable (default 200ms)
- Hide debounce: 200ms grace period
- `hideOnHover: false` allows mousing over tooltip content

### Accessibility
- `role="tooltip"`
- `tabIndex={0}` for keyboard navigation
- Focus outline on keyboard focus
- Escape key dismissal
- Focus trap support for complex tooltips

## Usage Examples

```tsx
import { Tooltip, SimpleTooltip, TooltipPosition } from "@/components/ui";

// Simple text tooltip
<SimpleTooltip text="Delete this item">
  <button>Delete</button>
</SimpleTooltip>

// Full-featured tooltip
<Tooltip
  content={<div>Rich <strong>HTML</strong> content</div>}
  position={TooltipPosition.ABOVE}
  delay={300}
  showPointer
  actions={[
    { label: "Copy", onClick: () => navigator.clipboard.writeText("...") }
  ]}
  showHoverHint
>
  <span>Hover me</span>
</Tooltip>

// Imperative usage
const tooltip = createTooltip({
  content: "Dynamic tooltip",
  position: TooltipPosition.BELOW,
});
```

## CSS Custom Properties

The tooltip respects these CSS variables for theming:

```css
--fabric-tooltip-background    /* Main background */
--fabric-tooltip-foreground    /* Text color */
--fabric-tooltip-border        /* Border color */
--fabric-tooltip-shadow        /* Box shadow color */
--fabric-tooltip-link          /* Link color */
--fabric-tooltip-link-active   /* Link hover/active color */
--fabric-tooltip-code-bg       /* Inline code background */
--fabric-tooltip-statusbar-bg  /* Actions row background */
--fabric-tooltip-focus-border  /* Focus outline color */
```

## Deviations from VS Code

1. **Framework**: SolidJS instead of vanilla TypeScript
2. **Portal rendering**: Uses SolidJS Portal for DOM injection
3. **Simplified scrollbar**: Uses standard CSS scrollbar styling
4. **No IntersectionObserver**: Scroll hide implemented via event listener

## Future Enhancements

- [ ] Add `HoverService` singleton for managed hovers
- [ ] Implement group ID for instant hover transitions
- [ ] Add markdown content rendering support
- [ ] Implement full focus trap with tab loop
- [ ] Add touch device support

---
*Generated: 2025-12-26*
*Source: VS Code UI Analysis Document #08*
