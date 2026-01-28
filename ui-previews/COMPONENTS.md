# Cortex TUI Components - ASCII Previews

This document contains ASCII art previews of all UI components in the `cortex-tui-components` crate.

> Generated automatically by `cargo run -p cortex-tui-components --example dump_previews`

---

## Table of Contents

- [Card](#card-component)
- [Modal](#modal-component)
- [Dropdown](#dropdown-component)
- [TextInput](#textinput-component)
- [Panel](#panel-component)
- [Selector](#selector-component)
- [CheckboxGroup](#checkboxgroup-component)
- [RadioGroup](#radiogroup-component)
- [ScrollableList](#scrollablelist-component)
- [Toast](#toast-component)
- [LoadingSpinner](#loadingspinner-component)
- [KeyHintsBar](#keyhintsbar-component)
- [Popup](#popup-component)
- [Form](#form-component)
- [Border Styles](#border-styles)

---

### Card Component

A bordered container with optional title and key hints.

**Normal Card:**
```
╭ Example Card ────────────────────────╮
│                                      │
│                                      │
│                                      │
│                                      │
│                                      │
│ [Enter] Select  [Esc] Close          │
╰──────────────────────────────────────╯
```

**Focused Card:**
```
╭ Focused Card ────────────────────────╮
│                                      │
│                                      │
│                                      │
│                                      │
│                                      │
│ [Enter] Select                       │
╰──────────────────────────────────────╯
```

---

### Modal Component

Overlay dialog for confirmations and input.

```
                                                  
  ╭ Confirm Action ───────────────────────────╮   
  │                                           │   
  │                                           │   
  │                                           │   
  │                                           │   
  │                                           │   
  │ [Enter] Confirm  [Esc] Cancel             │   
  ╰───────────────────────────────────────────╯   
                                                  
```

---

### Dropdown Component

Compact dropdown menu with selection.

```
╭ Select ────────────────────╮               
│ Option 1 - First option    │               
│>Option 2 - Second option   │               
│ Option 3 - Third option    │               
╰────────────────────────────╯               
                                             
                                             
```

---

### TextInput Component

Single-line text input with cursor.

**Focused with value:**
```
Name: Hello World                       
```

**Empty with placeholder:**
```
Enter your name...                      
```

**Password (masked):**
```
Password: *********                     
```

---

### Panel Component

Resizable panel container for layouts.

```
╭ Side Panel ───────────╮
│                       │
│                       │
│                       │
│                       │
│                       │
│                       │
│                       │
│                       │
╰───────────────────────╯
```

---

### Selector Component

Selection list with keyboard shortcuts and search.

```
╭ Select Fruit ─────────────────────────────╮
│  [a] Apple                                │
│> [b] Banana (current)                     │
│  [c] Cherry (default)                     │
│  Date                         Unavailable │
│  Elderberry                               │
│                                           │
│                                           │
╰───────────────────────────────────────────╯
```

---

### CheckboxGroup Component

Multi-selection checkbox list.

```
> [x] Enable notifications         
  [ ] Dark mode                    
  [x] Auto-save                    
  [ ] Disabled option              
```

---

### RadioGroup Component

Single-selection radio button list.

```
  ( ) Small              
> (*) Medium             
  ( ) Large              
```

---

### ScrollableList Component

Scrollable list with selection.

```
> Item 1 Description                    
  Item 2 Another desc                   
  Item 3                                
  Item 4 More info                      
  Item 5                                
```

---

### Toast Component

Notification messages with severity levels.

**Info:**
```
 [i] Operation completed successfully        
```

**Success:**
```
 [+] File saved!                             
```

**Warning:**
```
 [!] Low disk space                          
```

**Error:**
```
 [x] Connection failed                       
```

---

### LoadingSpinner Component

Loading indicators with various styles.

**Dots:**
```
⠋ Loading (Dots)         
```

**Line:**
```
| Loading (Line)         
```

**Braille:**
```
⣾ Loading (Braille)      
```

**Blocks:**
```
▖ Loading (Blocks)       
```

---

### KeyHintsBar Component

Keyboard shortcut hints display.

```
 [↑↓] Navigate  [Enter] Select  [Esc] Cancel  [/] Search    
```

---

### Popup Component

Inline popup for autocomplete and tooltips.

```
╭ Autocomplete ──────────────╮
│                            │
│                            │
│                            │
╰────────────────────────────╯
```

---

### Form Component

Multi-field form with validation.

```
  Username *                                      
  john_doe                                        
                                                  
  Password *                                      
                                                  
                                                  
  Enable Notifications                            
  OFF                                             
                                                  
  Theme                                           
  Light                                           
                                                  
                    [ Submit ]                    
                                                  
```

---

### Border Styles

Available border styles for components.

**Rounded (default):**
```
╭ Rounded (default) ────╮
│                       │
│                       │
│                       │
╰───────────────────────╯
```

**Single:**
```
┌ Single ───────────────┐
│                       │
│                       │
│                       │
└───────────────────────┘
```

**Double:**
```
╔ Double ═══════════════╗
║                       ║
║                       ║
║                       ║
╚═══════════════════════╝
```

**ASCII:**
```
+ ASCII ----------------+
|                       |
|                       |
|                       |
+-----------------------+
```

