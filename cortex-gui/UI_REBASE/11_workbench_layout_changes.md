# Workbench Layout Rebase - VS Code Specifications

## Summary

This document summarizes the changes made to Fabric Desktop to align with VS Code workbench layout specifications from `11_workbench_layout_parts.md`.

## Changes Applied

### 1. Layout.tsx - Constants Updated

**File:** `src/components/Layout.tsx`

Added VS Code-compliant layout constants:

| Constant | Value | VS Code Spec |
|----------|-------|--------------|
| `ACTIVITY_BAR_WIDTH` | 48px | Activity bar fixed width |
| `TITLEBAR_HEIGHT` | 35px | Part.TITLE_HEIGHT |
| `STATUSBAR_HEIGHT` | 22px | Standard statusbar |
| `PANEL_HEADER_HEIGHT` | 35px | Part.HEADER_HEIGHT |
| `COMMAND_CENTER_HEIGHT` | 22px | Command center height |
| `COMMAND_CENTER_WIDTH` | 38vw | Command center width |
| `COMMAND_CENTER_MAX_WIDTH` | 600px | Max command center width |

---

### 2. Header.tsx - Titlebar Updated

**File:** `src/components/Header.tsx`

Changes:
- ✅ Height changed from 56px (`h-14`) to **35px** (VS Code standard)
- ✅ Added `z-index: 2500` (VS Code titlebar z-index)
- ✅ Added `-webkit-app-region: drag` for window dragging
- ✅ Added `data-tauri-drag-region` attribute
- ✅ Interactive elements marked with `-webkit-app-region: no-drag`
- ✅ Icon sizes standardized to 16px (VS Code codicon size)
- ✅ Added VS Code class structure (`.part.titlebar`, `.titlebar-left`, `.titlebar-right`)

---

### 3. StatusBar.tsx - Already Compliant

**File:** `src/components/StatusBar.tsx`

✅ Already implements VS Code specifications:
- Height: 22px
- Font size: 11-12px
- Line height: 22px
- Left/right items layout

---

### 4. Sidebar Activity Bar - Already Compliant

**File:** `src/components/Layout.tsx` (SidebarPanel component)

✅ Already implements:
- Activity bar width: 48px (`SIDEBAR_COLLAPSED_WIDTH`)
- 48x48px action areas for icons
- Active item indicator (2px left border)

---

### 5. styles/index.css - Design Tokens Added

**File:** `src/styles/index.css`

#### VS Code Workbench Layout Dimensions

```css
/* Part Heights - VS Code Standards */
--fabric-height-titlebar: 35px;
--fabric-height-statusbar: 22px;
--fabric-height-panel-title: 35px;
--fabric-height-panel-header: 35px;

/* Activity Bar - 48px fixed width */
--fabric-width-activitybar: 48px;

/* Command Center */
--fabric-height-command-center: 22px;
--fabric-width-command-center: 38vw;
--fabric-width-command-center-max: 600px;
```

#### Z-Index Hierarchy

| Level | Z-Index | Component |
|-------|---------|-----------|
| Base | 0 | Activity Bar background |
| Workbench | 1 | Base container |
| Badge | 2 | Icon overlays |
| Progress | 5 | Loading indicators |
| Tab Regular | 6 | Standard tabs |
| Tab Hover | 8 | Hovered tabs |
| Tab Sticky | 10-11 | Pinned tabs |
| Drop Overlay | 12 | Drag-drop |
| Banner | 100 | Banner actions |
| **Notifications** | **1000** | Toast/center |
| **Titlebar** | **2500** | Menu, command center |
| **Window Controls** | **3000** | Min/max/close buttons |
| **Drop Target** | **10000** | High-priority drag |
| Highest | 100000 | Critical overlays |

---

### 6. Platform-Specific Styles

#### macOS

```css
/* Titlebar direction reversed for traffic lights */
[data-platform="darwin"] .part.titlebar {
  flex-direction: row-reverse;
}

/* Window controls - 70px */
[data-platform="darwin"] .window-controls-container {
  width: 70px;
}

/* Border radius - Standard: 10px, Tahoe: 16px */
[data-platform="darwin"]:not([data-fullscreen="true"]) {
  border-radius: 10px;
}

[data-platform="darwin"][data-os-version="tahoe"]:not([data-fullscreen="true"]) {
  border-radius: 16px;
}

/* Status bar corner radius matches window */
[data-platform="darwin"]:not([data-fullscreen="true"]) .part.statusbar {
  border-bottom-right-radius: 10px;
  border-bottom-left-radius: 10px;
}
```

#### Windows/Linux

```css
/* Window controls - 138px / zoom */
[data-platform="win32"] .window-controls-container,
[data-platform="linux"] .window-controls-container {
  width: calc(138px / var(--zoom-factor, 1));
}

/* Window control icons - 46px each */
.window-controls-container > .window-icon {
  width: 46px;
}

/* Resizer at top - 4px */
.part.titlebar .resizer {
  height: 4px;
}
```

---

## Verification Checklist

| Specification | Status | Notes |
|---------------|--------|-------|
| Activity bar: 48px width | ✅ | Already implemented |
| Statusbar: 22px height | ✅ | Already implemented |
| Title area: 35px height | ✅ | Updated |
| Command center: 22px height, 38vw/600px | ✅ | CSS vars added |
| Z-index: Titlebar (2500-3000) | ✅ | Implemented |
| Z-index: Notifications (1000) | ✅ | Implemented |
| Z-index: Drop targets (10000) | ✅ | Implemented |
| macOS border-radius: 10px | ✅ | Implemented |
| macOS Tahoe border-radius: 16px | ✅ | Implemented |
| Window controls hover states | ✅ | Implemented |

---

## Files Modified

1. `src/components/Layout.tsx` - Layout constants
2. `src/components/Header.tsx` - Titlebar styling
3. `src/styles/index.css` - Design tokens and platform styles

## Source Reference

All specifications derived from: `C:\Users\mathi\Documents\orion\vscode\UI_ANALYSIS\11_workbench_layout_parts.md`

---

*Generated: 2025-12-26*
