# Dialog Modal Components - VS Code Rebase Summary

## Overview

Rebased Cortex Desktop dialog/modal components to match VS Code specifications from the analysis document `06_dialog_modal_components.md`.

## Files Modified

### 1. `src/styles/modal.css`

**Complete rewrite** to match VS Code dialog specifications.

#### New CSS Custom Properties (Design Tokens)
```css
:root {
  /* Core dimensions */
  --dialog-min-width: 500px;
  --dialog-min-width-vertical: 350px;
  --dialog-max-width: 90vw;
  --dialog-min-height: 75px;
  --dialog-padding: 10px;
  --dialog-border-radius: 3px;

  /* Icon sizes */
  --dialog-icon-size-horizontal: 48px;
  --dialog-icon-size-vertical: 64px;

  /* Typography */
  --dialog-message-title-font-size: 18px;
  --dialog-message-line-height: 22px;

  /* Z-index layers */
  --dialog-modal-z-index: 2575;
  --dialog-dropdown-z-index: 2600;

  /* Overlay */
  --dialog-backdrop-color: rgba(0, 0, 0, 0.3);
}
```

#### Key Changes
1. **Modal Backdrop** (`.modal-overlay`, `.monaco-dialog-modal-block`)
   - Changed: `z-index: 1000` → `z-index: 2575` (VS Code spec)
   - Changed: `background: rgba(0,0,0,0.5)` → `rgba(0,0,0,0.3)`
   - Added: `.dimmed` variant class support

2. **Dialog Container** (`.modal`, `.monaco-dialog-box`)
   - Changed: `min-width: 400px` → `500px`
   - Changed: `border-radius: 4px` → `3px`
   - Added: `flex-direction: column-reverse` (VS Code layout pattern)
   - Added: `transform: translate3d(0,0,0)` for GPU acceleration
   - Added: ARIA support for `role="dialog"`

3. **New Layout Structure**
   - Added: `.dialog-toolbar-row` (close button area, 22px height)
   - Added: `.dialog-message-row` (icon + content area)
   - Added: `.dialog-buttons-row` (action buttons)
   - Added: `.dialog-footer-row` (optional footer)

4. **Dialog Types Support**
   - Added: `.dialog-type-info`, `.dialog-type-error`, `.dialog-type-warning`
   - Added: `.dialog-type-question`, `.dialog-type-pending`, `.dialog-type-none`
   - Added: Icon color classes with type-specific colors

5. **Platform-Aware Button Placement**
   - Added: `.platform-windows` (Primary first, Cancel last)
   - Added: `.platform-mac`, `.platform-linux` (Cancel first, Primary last)

6. **Focus Trapping Styles**
   - Added: `data-focus-trap` attribute support
   - Added: Consistent `:focus-visible` styling with 2px offset

---

### 2. `src/components/ApprovalDialog.tsx`

**Major rewrite** to implement VS Code dialog structure and behavior.

#### New Features
1. **Dialog Type System**
   - Added `DialogType` export: `"info" | "error" | "warning" | "question" | "pending" | "none"`
   - Added `DialogIcon` component with type-specific icons and colors
   - ApprovalDialog now uses `dialog-type-question`

2. **Platform Detection**
   - Added `getPlatform()` function detecting Windows/macOS/Linux
   - Button ordering automatically adjusts per platform

3. **Focus Trapping Implementation**
   - Circular Tab navigation (VS Code spec)
   - Arrow key navigation support
   - Escape key to close (deny action)
   - Alt key prevention within dialog
   - Initial focus on primary button

4. **VS Code Layout Structure**
   - Uses `flex-direction: column-reverse` DOM ordering
   - Structure: Buttons Row → Message Row → Toolbar Row
   - Visual order: Toolbar → Message → Buttons

5. **Accessibility**
   - Added `role="dialog"` and `aria-modal="true"`
   - Added `aria-labelledby` and `aria-describedby`
   - Added `tabIndex={-1}` for programmatic focus
   - Added `data-focus-trap="true"` attribute

6. **New CSS Classes Used**
   - `.modal-overlay.dimmed`
   - `.dialog-shadow`
   - `.modal.dialog-type-question`
   - `.modal-toolbar-row`, `.modal-message-row`, `.modal-buttons-row`
   - `.modal-icon.modal-icon-question`
   - `.modal-button.modal-button-primary`, `.modal-button-secondary`
   - `.platform-windows` / `.platform-mac` / `.platform-linux`

---

### 3. `src/components/SettingsDialog.tsx`

**Updated** to use VS Code modal backdrop and focus trapping.

#### Changes
1. **Import Updates**
   - Added: `onMount`, `onCleanup` from solid-js

2. **Modal Backdrop**
   - Changed: Inline backdrop styles → `.modal-overlay.dimmed` class
   - Uses VS Code z-index (2575) and background color

3. **Dialog Container**
   - Added: `.dialog-shadow` wrapper
   - Added: VS Code CSS custom properties for dimensions
   - Added: `role="dialog"`, `aria-modal="true"`, `aria-labelledby`
   - Added: `tabIndex={-1}` and `data-focus-trap="true"`

4. **Focus Trapping Implementation**
   - Added `dialogRef` signal for DOM reference
   - Added `getFocusableElements()` function
   - Added `handleKeyDown()` with:
     - Escape key to close
     - Circular Tab navigation
     - Alt key prevention
   - Added `handleBackdropClick()` for click-outside behavior
   - Initial focus on search input when dialog opens

---

## VS Code Specifications Implemented

| Specification | Status |
|---------------|--------|
| Modal backdrop z-index 2575 | ✅ |
| Backdrop color rgba(0,0,0,0.3) | ✅ |
| Dialog min-width 500px | ✅ |
| Dialog max-width 90vw | ✅ |
| Border-radius 3px | ✅ |
| Padding 10px | ✅ |
| flex-direction: column-reverse | ✅ |
| Six dialog types (info, error, warning, question, pending, none) | ✅ |
| Platform-aware button placement | ✅ |
| Focus trapping with circular Tab navigation | ✅ |
| Escape key handling | ✅ |
| Arrow key navigation | ✅ |
| Alt key prevention | ✅ |
| Backdrop click behavior | ✅ |
| Initial focus management | ✅ |
| ARIA accessibility attributes | ✅ |

---

## Testing Recommendations

1. **Visual Testing**
   - Verify backdrop opacity matches VS Code (30% black)
   - Check dialog dimensions (min-width 500px)
   - Confirm border-radius is 3px (slightly less rounded)

2. **Focus Trapping**
   - Tab through all focusable elements
   - Verify Tab wraps from last to first element
   - Verify Shift+Tab wraps from first to last
   - Test arrow key navigation between buttons

3. **Keyboard Handling**
   - Press Escape to close dialogs
   - Verify Alt key does nothing in dialog
   - Test Enter on focused buttons

4. **Platform Testing**
   - Windows: Buttons should be [Primary] [Secondary]
   - macOS/Linux: Buttons should be [Secondary] [Primary]

5. **Accessibility**
   - Test with screen reader
   - Verify ARIA attributes are announced correctly
   - Check focus indicators are visible

---

## Breaking Changes

1. **CSS Class Names**: Some existing classes now have different default styles
2. **Z-Index**: Modal z-index changed from 1000 to 2575
3. **Backdrop**: Lighter background (0.3 vs 0.5 opacity)
4. **Border Radius**: Reduced from 4px to 3px
5. **Focus Styles**: Now use 2px outline offset

---

*Generated: December 26, 2025*
