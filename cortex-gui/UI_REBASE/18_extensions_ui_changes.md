# Extensions UI Rebase - VS Code Specifications Applied

## Summary
Rebased Cortex Desktop Extensions UI components to match VS Code specifications from the analysis document `18_extensions_ui.md`. All changes implement pixel-perfect VS Code styling for the extensions viewlet, list items, editor, and action buttons.

---

## Files Modified

### 1. `src/styles/extensions.css` (NEW FILE)
Created comprehensive CSS file with all VS Code extension styling specifications.

**Key Implementations:**
- **17 Color CSS Variables:**
  - `--vscode-extensionButton-background` (#0e639c)
  - `--vscode-extensionButton-foreground` (#ffffff)
  - `--vscode-extensionButton-hoverBackground` (#1177bb)
  - `--vscode-extensionButton-separator` (rgba(255, 255, 255, 0.4))
  - `--vscode-extensionButton-prominentBackground` (#0e639c)
  - `--vscode-extensionButton-prominentForeground` (#ffffff)
  - `--vscode-extensionButton-prominentHoverBackground` (#1177bb)
  - `--vscode-extensionIcon-preReleaseForeground` (#1d9271)
  - `--vscode-extensionIcon-verifiedForeground` (#0e639c)
  - `--vscode-editorError-foreground` (#f14c4c)
  - `--vscode-editorWarning-foreground` (#cca700)
  - `--vscode-editorInfo-foreground` (#3794ff)
  - `--vscode-descriptionForeground` (#8e8e90)
  - `--vscode-disabledForeground` (#6b6b6b)
  - `--vscode-panelTitle-inactiveForeground` (#8e8e90)
  - `--vscode-panelTitle-activeForeground` (#e7e7e7)
  - `--vscode-panelTitle-activeBorder` (#0e639c)

- **Responsive Breakpoints:**
  - `.extensions-viewlet` - Normal view (full layout, 42px icons)
  - `.extensions-viewlet.narrow` - Narrow view (24px icons, 100px max button width)
  - `.extensions-viewlet.mini` - Mini view (icon container hidden, ratings hidden)
  - `.extension-editor .details.narrow` - Editor narrow (additional details hidden)

- **Button Styling:**
  - `border-radius: 2px` for all action buttons
  - Split button separator styling (16px outer/10px inner for list, 22px outer/16px inner for editor)
  - Max-widths: 150px (list), 300px (editor), 100px (narrow)

---

### 2. `src/components/extensions/ExtensionCard.tsx`
Updated extension card component with VS Code specifications.

**Changes:**
- Added `ViewportMode` type export ("normal" | "narrow" | "mini")
- Added `viewportMode` prop to support responsive breakpoints
- **Rating Stars Widget:**
  - Implemented `3px margin-left` between stars (VS Code spec)
  - Set empty stars to `opacity: 0.75` (VS Code spec)
  - Added `margin-left: 6px` for rating count
- **Action Buttons (List View):**
  - Changed `border-radius` from custom to `2px`
  - Changed `line-height` to `14px` (VS Code list item spec)
  - Added `max-width: 150px` (or 100px for narrow viewport)
  - Changed border to `1px solid var(--vscode-button-border, transparent)`
  - Updated colors to use VS Code variables (`--vscode-extensionButton-*`)
  - Added hover state using `--vscode-extensionButton-hoverBackground`
- **Action Buttons (Grid View):**
  - Applied same VS Code specifications
  - Changed gap from `8px` to `6px` (VS Code spec)

---

### 3. `src/components/extensions/ExtensionDetail.tsx`
Updated extension detail/editor component with VS Code specifications.

**Changes:**
- **StarRating Component:**
  - Implemented `3px margin-left` between stars
  - Set empty stars to `opacity: 0.75`
  - Added `margin-left: 6px` for count display
- **TabButton Component (Navbar):**
  - Changed `font-size` to `11px` (VS Code spec)
  - Changed `line-height` to `36px` (VS Code spec)
  - Changed border-bottom to `1px solid` (was 2px)
  - Updated colors to use `--vscode-panelTitle-*` variables
- **Action Buttons (Editor View):**
  - Changed `border-radius` to `2px`
  - Changed `line-height` to `22px` (VS Code editor spec)
  - Added `max-width: 300px` (VS Code editor spec)
  - Changed `font-weight` to `600` (VS Code editor spec)
  - Updated colors to use `--vscode-extensionButton-prominent*` variables
  - Updated disabled opacity to `0.4` (VS Code spec)

---

### 4. `src/components/extensions/ExtensionMarketplace.tsx`
Updated marketplace view with VS Code specifications.

**Changes:**
- Added `ViewportMode` import
- Added CSS import for `extensions.css`
- **Tab Navigation:**
  - Changed `font-size` to `11px`
  - Changed `line-height` to `36px`
  - Changed padding to `0 16px` (was 12px 20px)
  - Added `padding-left: 20px` to container (VS Code navbar spec)
  - Changed border-bottom to `1px solid` (was 2px)
  - Updated colors to use `--vscode-panelTitle-*` variables
  - Added appropriate CSS classes (`tab active`, `tab inactive`)

---

### 5. `src/components/extensions/ExtensionsPanel.tsx`
Updated extensions panel (sidebar viewlet) with VS Code specifications.

**Changes:**
- Added `ViewportMode` import
- Added CSS import for `extensions.css`
- Added `viewportMode` signal for responsive support
- **Container:**
  - Added `extensions-viewlet` class with dynamic viewport mode
  - Changed color to use `--vscode-foreground`
- **Header:**
  - Changed height to `41px` (VS Code viewlet header spec)
  - Changed padding to `0 12px`
  - Changed border to use `--vscode-panelSection-border`
- **ExtensionCard:**
  - Added `viewportMode` prop to support responsive breakpoints

---

## VS Code Specifications Implemented

### Rating Stars
| Property | Value |
|----------|-------|
| Star margin-left | 3px (between stars) |
| Empty star opacity | 0.75 |
| Count margin-left | 6px |
| Small variant font-size | 80% |

### Install Buttons (List View)
| Property | Value |
|----------|-------|
| border-radius | 2px |
| line-height | 14px (16px with margin) |
| max-width | 150px (normal), 100px (narrow) |
| padding | 0 5px |
| margin-left | 6px between buttons |

### Install Buttons (Editor View)
| Property | Value |
|----------|-------|
| border-radius | 2px |
| line-height | 22px |
| max-width | 300px |
| font-weight | 600 |
| padding | 0 8px |

### Split Button Separator
| Context | Outer Height | Inner Height |
|---------|--------------|--------------|
| List Item | 16px | 10px |
| Editor | 22px | 16px |
| margin-top (list) | 2px | - |

### Responsive Breakpoints
| Mode | Icon Size | Icon Padding | Max Button Width | Hidden Elements |
|------|-----------|--------------|------------------|-----------------|
| Normal | 42x42px | 14px | 150px | None |
| Narrow | 24x24px | 8px | 100px | Badge |
| Mini | Hidden | - | - | Icon, Ratings, Bookmark |

### Navbar Tabs
| Property | Value |
|----------|-------|
| font-size | 11px |
| line-height | 36px |
| border-bottom | 1px solid |
| padding | 0 16px |
| container padding-left | 20px |

---

## Verification Checklist
- [x] Rating stars: 3px margin-left between stars
- [x] Rating stars: 0.75 opacity for empty stars
- [x] Install buttons: 2px border-radius
- [x] Install buttons: line-height 14px (list) / 22px (editor)
- [x] Split button separator styling defined in CSS
- [x] Max-widths: 150px (list), 300px (editor), 100px (narrow)
- [x] 17 color CSS variables defined
- [x] Responsive breakpoints (mini, narrow, normal, editor narrow)
- [x] All components import extensions.css
