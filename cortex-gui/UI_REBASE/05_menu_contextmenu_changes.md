# Menu & Context Menu Components - UI Rebase Summary

## Overview
Rebased Cortex Desktop menu components to match VS Code specifications from `05_menu_contextmenu_components.md`.

## Files Modified

### 1. `src/styles/menu.css` (Created)
New dedicated menu stylesheet implementing VS Code's menu system specifications.

**Key Implementations:**
- CSS custom properties for IMenuStyles interface (12 color properties)
- Menu container with 160px min-width, 5px border-radius
- Menu items with 2em height, 4px border-radius
- VS Code timing tokens (submenu show: 250ms, hide: 750ms, fade-in: 83ms)
- Separator styling with 0px height and border-bottom
- Scrollbar specifications (7px width)
- Platform-specific font stacks (Windows, macOS, Linux)
- High contrast mode support
- Mnemonic support classes

### 2. `src/styles/index.css` (Modified)
Added import for the new menu.css file:
```css
@import "./menu.css";
```

### 3. `src/components/MenuBar.tsx` (Modified)

**Added IMenuStyles Interface:**
```typescript
interface IMenuStyles {
  shadowColor: string;
  borderColor: string;
  foregroundColor: string;
  backgroundColor: string;
  selectionForegroundColor: string;
  selectionBackgroundColor: string;
  selectionBorderColor: string;
  separatorColor: string;
  scrollbarShadow: string;
  scrollbarSliderBackground: string;
  scrollbarSliderHoverBackground: string;
  scrollbarSliderActiveBackground: string;
}
```

**Added MENU_COLORS Constant:**
- All 12 VS Code menu color properties
- Ayu Dark theme colors applied

**Added MENU_TIMINGS Constant:**
- `submenuShowDelay: 250ms` - RunOnceScheduler show delay
- `submenuHideDelay: 750ms` - When focus leaves
- `fadeInDuration: 83ms` - Context view fade-in animation
- `transformTransition: 50ms` - Item transform transition
- `mouseUpDebounce: 100ms` - Prevent accidental clicks

**Updated MENU_STYLES:**
- `minWidth: "160px"` (VS Code spec)
- `borderRadius: "5px"` for menu container
- `borderRadius: "4px"` for menu items
- `height: "2em"` for menu items
- `margin: "0 4px"` for menu items
- Label padding: `"0 2em"`
- Keybinding padding: `"0 1em"`, opacity: 0.7
- Submenu indicator padding: `"0 1.8em"`
- Check icon width: `"2em"`
- Separator: 0px height with border-bottom
- Animation: 83ms linear (VS Code fade-in spec)

**Updated Animation Keyframes:**
- Removed transform scale animation
- Using pure opacity fade-in (VS Code spec)
- Added `.menu-item-transition` class for 50ms transform

### 4. `src/components/editor/EditorContextMenu.tsx` (Modified)

**Added IContextMenuStyles Interface:**
Same 12-property interface as MenuBar

**Added CONTEXT_MENU_COLORS Constant:**
- Matching VS Code color specifications

**Added CONTEXT_MENU_TIMINGS Constant:**
- Same timing values as MenuBar

**Updated CONTEXT_MENU_STYLES:**
- `minWidth: "160px"` (was 200px)
- `borderRadius: "5px"` for container (was 8px)
- `borderRadius: "4px"` for items
- `height: "2em"` for items (was 28px)
- `fontSize: "13px"` (was 12px)
- Label padding: `"0 2em"`
- Keybinding padding: `"0 1em"`, fontSize: "12px", opacity: 0.7
- Submenu indicator padding: `"0 1.8em"`
- Check icon width: `"2em"`
- Separator: 5px vertical margin, border-bottom style
- Animation: 83ms linear fade-in

**Updated Animation Keyframes:**
- Pure opacity fade-in (removed scale transform)
- Added `.context-menu-item-transition` class

## VS Code Specifications Applied

### Menu Dimensions
| Property | VS Code Spec | Applied |
|----------|--------------|---------|
| Min Width | 160px | ✅ |
| Menu Border Radius | 5px | ✅ |
| Item Border Radius | 4px | ✅ |
| Item Height | 2em | ✅ |
| Item Margin | 0 4px | ✅ |
| Font Size | 13px | ✅ |
| Padding | 4px 0 | ✅ |

### Timing Specifications
| Property | VS Code Spec | Applied |
|----------|--------------|---------|
| Submenu Show Delay | 250ms | ✅ |
| Submenu Hide Delay | 750ms | ✅ |
| Fade-in Animation | 83ms | ✅ |
| Transform Transition | 50ms | ✅ |
| Mouse Up Debounce | 100ms | ✅ |

### Label & Keybinding
| Property | VS Code Spec | Applied |
|----------|--------------|---------|
| Label Padding | 0 2em | ✅ |
| Keybinding Padding | 0 1em | ✅ |
| Keybinding Font Size | 12px | ✅ |
| Keybinding Opacity | 0.7 | ✅ |
| Keybinding Disabled Opacity | 0.4 | ✅ |
| Submenu Indicator Padding | 0 1.8em | ✅ |

### Separator
| Property | VS Code Spec | Applied |
|----------|--------------|---------|
| Height | 0px | ✅ |
| Margin | 5px 0 | ✅ |
| Border Bottom | 1px solid | ✅ |

### IMenuStyles (12 Color Properties)
| Property | Applied |
|----------|---------|
| shadowColor | ✅ |
| borderColor | ✅ |
| foregroundColor | ✅ |
| backgroundColor | ✅ |
| selectionForegroundColor | ✅ |
| selectionBackgroundColor | ✅ |
| selectionBorderColor | ✅ |
| separatorColor | ✅ |
| scrollbarShadow | ✅ |
| scrollbarSliderBackground | ✅ |
| scrollbarSliderHoverBackground | ✅ |
| scrollbarSliderActiveBackground | ✅ |

### Platform-Specific Behaviors
| Platform | Font Stack | Applied |
|----------|------------|---------|
| Windows | "Segoe WPC", "Segoe UI", sans-serif | ✅ (CSS) |
| macOS | -apple-system, BlinkMacSystemFont, sans-serif | ✅ (CSS) |
| Linux | system-ui, "Ubuntu", "Droid Sans", sans-serif | ✅ (CSS) |

## Additional Features Implemented

1. **Scrollbar Styling**: 7px scrollbar width with VS Code color scheme
2. **High Contrast Mode**: Support for `.hc-black` and `.hc-light` classes
3. **Mnemonic Support**: Classes for showing underlines when Alt is pressed
4. **Shadow DOM Support**: Host context selectors for platform fonts
5. **Legacy Compatibility**: Bridge classes for existing `.menu-dropdown` and `.context-menu`

## Notes

- Animations now use linear easing per VS Code spec (was cubic-bezier)
- Removed transform scale effects in favor of pure opacity fade
- Check icons reserve space with `visibility: hidden` when unchecked
- Submenu timing delays are defined but require JavaScript implementation for full behavior
