# Editor Contrib Features - Rebase Summary

## Overview

This document summarizes the changes made to rebase Fabric Desktop editor contribution features to match VS Code specifications.

**Source Analysis:** `C:\Users\mathi\Documents\orion\vscode\UI_ANALYSIS\20_editor_contrib_features.md`

**Date:** 2025-12-26

---

## Files Modified

### 1. `src/styles/editor-features.css` (Created)

New comprehensive CSS file containing all VS Code editor feature specifications:

- **CSS Variables/Design Tokens** for widget backgrounds, foregrounds, borders, shadows
- **Find Widget** styles (z-index 35, 419px width, 33px height, slide animation)
- **Suggest Widget** styles (z-index 40, 430px width, flex layout, 3px border-radius)
- **Hover Widget** styles (3px border-radius, copy button reveal on hover)
- **Parameter Hints** styles (z-index 39, 440px max width)
- **Light Bulb Widget** styles (3 color variants: standard #f0b000, auto-fix #75beff, AI accent)
- **Rename Widget** styles (z-index 100 - highest)
- **Color Picker** styles (190px height)
- **Inline Completions** styles (italic, opacity 0.7, ghost text)
- **CodeLens Widget** styles (fade-in animation)
- **Peek View Widget** styles
- **Animation utilities** (slide-in, fade-in, spinner)

### 2. `src/components/BufferSearch.tsx`

**Find Widget Specifications Applied:**

| Property | Before | After (VS Code) |
|----------|--------|-----------------|
| z-index | 90 | **35** |
| Width | 400px | **419px** |
| Height | auto | **33px** (base) |
| Border radius | rounded-lg | **4px bottom corners only** |
| Animation | Custom slide-in | **transform 200ms linear translateY** |
| Box shadow | Custom | **0 0 8px 2px rgba(0,0,0,0.36)** |
| Matches count max-width | 70px | **69px** |
| Button dimensions | Variable | **16x16px, 3px padding, 5px border-radius** |
| Close button position | Relative | **Absolute: top 5px, right 4px** |

### 3. `src/components/ai/InlineAssistant.tsx`

**Suggest Widget Specifications Applied:**

| Property | Before | After (VS Code) |
|----------|--------|-----------------|
| z-index | 200 | **40** |
| Width | 480px | **430px** |
| Border radius | rounded-lg | **3px** |
| Layout | Block | **Flex column** |
| Border style | Shorthand | **Explicit solid 1px** |
| Box shadow | Custom | **0 0 8px 2px rgba(0,0,0,0.36)** |

**Hover Widget Specs for Diff View:**
- Border radius: **3px**
- Copy button reveal on hover pattern

### 4. `src/components/ai/EditPredictions.tsx`

**Inline Completions Specifications Applied:**

- Added `GHOST_TEXT_STYLES` constant with VS Code specs:
  - `fontStyle: "italic"`
  - `opacity: 0.7`
  - CSS variables for colors and borders
- Updated `acceptPrediction()` to include styles in event payload
- Updated `PredictionStatusIndicator` with:
  - z-index: **39** (inline suggestions hints)
  - padding: **4px**

### 5. `src/components/editor/LanguageTools.tsx`

**Light Bulb Widget - 3 Color Variants:**

| Variant | Color Variable | Fallback |
|---------|----------------|----------|
| Standard | `--editor-lightbulb-foreground` | **#f0b000** |
| Auto-fix | `--editor-lightbulb-autofix-foreground` | **#75beff** |
| AI | `--editor-lightbulb-ai-foreground` | accent |

**Code Actions Menu (Suggest Widget):**
- z-index: **40**
- Border radius: **3px**
- Flex column layout
- VS Code shadow: 0 0 8px 2px

**Rename Widget (Preview Panel):**
- z-index: **100** (highest in hierarchy)

**Context Menu:**
- z-index: **40**
- Border radius: **3px**
- VS Code shadow pattern

---

## Z-Index Hierarchy (VS Code Compliant)

| Component | Z-Index | Notes |
|-----------|---------|-------|
| Inline Edits Indicator | 34 | Below find widget |
| Find Widget | 35 | Search and replace |
| Parameter Hints | 39 | Function signature help |
| Inline Suggestions Hints | 39 | AI completions toolbar |
| Suggest Widget | 40 | Autocomplete dropdown |
| Code Actions Menu | 40 | Quick fixes |
| Context Menu | 40 | Right-click menu |
| Suggest Details Container | 41 | Documentation panel |
| Light Bulb | 50 | Above suggest widgets |
| Rename Box | 100 | Highest priority |

---

## Key CSS Variables Added

```css
/* Widget backgrounds */
--editor-widget-background
--editor-suggest-background
--editor-hover-background

/* Borders and shadows */
--editor-widget-border
--widget-shadow: rgba(0, 0, 0, 0.36)
--focus-border

/* Light bulb colors */
--editor-lightbulb-foreground: #f0b000
--editor-lightbulb-autofix-foreground: #75beff
--editor-lightbulb-ai-foreground

/* Ghost text */
--editor-ghost-text-foreground
--editor-ghost-text-background
--editor-ghost-text-border

/* Inline edits */
--inline-edit-modified-background: rgba(46, 160, 67, 0.15)
--inline-edit-original-background: rgba(248, 81, 73, 0.15)
--inline-edit-border-radius: 3px
```

---

## Animation Specifications

### Find Widget Slide
```css
transition: transform 200ms linear;
transform: translateY(calc(-100% - 10px)); /* Hidden */
transform: translateY(0); /* Visible */
```

### Inline Edit Indicator
```css
transition: opacity 0.2s ease-in-out;
transition-delay: 0.4s;
```

### CodeLens Fade-in
```css
@keyframes codelens-fadein {
  0% { opacity: 0; }
  100% { opacity: 1; }
}
animation: codelens-fadein 0.1s linear;
```

---

## Verification Checklist

- [x] Find widget: z-index 35, 419px width, 33px height, slide animation
- [x] Suggest widget: z-index 40, 430px width, resizable, flex layout
- [x] Hover: 3px border-radius, copy button reveal on hover
- [x] Parameter hints: z-index 39, 440px max width
- [x] Light bulb: 3 color variants (standard, auto-fix, AI)
- [x] Rename widget: z-index 100 (highest)
- [x] Color picker: 190px height (in CSS)
- [x] Inline completions: italic, opacity 0.7

---

## Notes

1. All changes maintain backward compatibility with existing functionality
2. CSS variables allow theme customization
3. Reduced motion media query included for accessibility
4. High contrast mode styles included in CSS file
5. Shadow pattern `0 0 8px 2px var(--widget-shadow)` used consistently
