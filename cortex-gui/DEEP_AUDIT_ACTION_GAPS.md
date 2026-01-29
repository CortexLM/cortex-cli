# Deep Audit Report: Cortex GUI Action Gaps

**Audit Date:** January 27, 2026  
**Auditor Role:** Senior Full-Stack Engineer / Lead QA  
**Project:** cortex-gui (Tauri + SolidJS IDE)

---

## Executive Summary

This deep audit identified **5 Critical Broken Bridges** where the frontend attempts to invoke backend commands that do not exist, **3 UX Improvement Areas** with missing visual feedback, and several **minor issues** that could affect user experience.

---

## 1. CRITICAL FAILURES: Broken Tauri Bridges

### 1.1 Missing DevContainer Backend Commands
**Severity:** 🔴 CRITICAL  
**Location:** `src/context/RemoteContext.tsx` (lines 1089-1237)

The frontend invokes the following DevContainer commands that have **NO backend implementation**:

| Frontend Invoke | Backend Status | Impact |
|-----------------|---------------|--------|
| `devcontainer_connect` | ❌ Missing | Cannot connect to dev containers |
| `devcontainer_start` | ❌ Missing | Cannot start dev containers |
| `devcontainer_stop` | ❌ Missing | Cannot stop dev containers |
| `devcontainer_remove` | ❌ Missing | Cannot remove dev containers |
| `devcontainer_save_config` | ❌ Missing | Cannot save devcontainer.json |
| `devcontainer_build` | ❌ Missing | Cannot build dev containers |
| `devcontainer_load_config` | ❌ Missing | Cannot load devcontainer.json |
| `devcontainer_list_features` | ❌ Missing | Cannot list available features |
| `devcontainer_list_templates` | ❌ Missing | Cannot list available templates |

**Impact:** The entire DevContainer feature is non-functional. UI elements exist but all actions fail silently or throw unhandled errors.

---

### 1.2 Missing VS Code Compatibility Commands
**Severity:** 🔴 CRITICAL  
**Location:** `src/context/CommandContext.tsx` (lines 76-113, 2957-2959)

| Frontend Invoke | Backend Status | Impact |
|-----------------|---------------|--------|
| `vscode_execute_builtin_command` | ❌ Missing | Extension builtin commands fail |
| `vscode_execute_command` | ❌ Missing | Extension commands fail |
| `vscode_get_command_palette_items` | ❌ Missing | Command palette missing extension items |

**Impact:** Extension commands registered in Command Palette cannot be executed. Users see commands but clicking them has no effect.

---

### 1.3 Missing Workspace Edit Command
**Severity:** 🔴 CRITICAL  
**Location:** `src/components/editor/RenameWidget.tsx` (lines 527, 603)

| Frontend Invoke | Backend Status | Impact |
|-----------------|---------------|--------|
| `apply_workspace_edit` | ❌ Missing | Rename refactoring fails |

**Impact:** The "Rename Symbol" (F2) refactoring feature appears to work in the editor preview but fails to persist changes to files.

---

### 1.4 Missing AI Stream Cancel Command  
**Severity:** 🟡 MEDIUM (currently commented out)  
**Location:** `src/context/AIContext.tsx` (line 636)

```typescript
// invoke("ai_cancel_stream", { threadId: state.activeThreadId }).catch((e) => {
```

**Status:** The command is commented out, indicating awareness of the missing backend. Users cannot cancel in-progress AI streams gracefully.

---

## 2. UX IMPROVEMENTS: Missing Visual Feedback

### 2.1 Silent Error Handling
**Location:** Multiple files

Several locations catch errors but provide no user feedback:

| File | Line | Issue |
|------|------|-------|
| `AppCore.tsx` | 397 | `unregister_window` fails silently |
| `App.tsx` | 392 | Same as above |
| `SSHContext.tsx` | 803 | SSH disconnect fails silently |
| `TestingContext.tsx` | 2005 | Test watcher stop fails silently |

**Recommendation:** Add toast notifications or status bar messages for these operations.

---

### 2.2 Incomplete View Implementation
**Location:** `src/components/AuxiliaryBar.tsx` (line 187)

The AuxiliaryBar shows "View not implemented" for unhandled view IDs in the right sidebar. This indicates planned but incomplete features.

**Currently Implemented Views:**
- ✅ outline
- ✅ timeline  
- ✅ chat
- ❌ Other views show fallback message

---

### 2.3 Backend Command Not Found Warning
**Location:** `src/context/TestingContext.tsx` (line 344)

```typescript
// Backend command not implemented - use fallback detection (this is expected)
```

This is documented but indicates feature parity gaps.

---

## 3. NAVIGATION & UI INTEGRITY

### 3.1 Event Listeners Audit ✅
All major components have proper event handlers:

| Component | Status |
|-----------|--------|
| TitleBar.tsx | ✅ All window controls functional |
| ActivityBar.tsx | ✅ All tab buttons have handlers |
| MenuBar.tsx | ✅ All menu items have actions |
| Sidebar.tsx | ✅ All action buttons functional |
| Layout.tsx | ✅ Resize handles work correctly |

### 3.2 Dead Navigation Links
**None found.** All navigation links in the sidebar properly update SolidJS signals.

---

## 4. IDE-SPECIFIC FLOW AUDIT

### 4.1 File System Operations ✅
- "New File" → Triggers `fs_create_file` ✅
- "Open Folder" → Uses Tauri dialog + `create_new_window` ✅  
- "Save" → Calls `fs_write_file` ✅

### 4.2 Process Management
- "Run" (Debug) → `debug_start_session` ✅ (backend exists)
- "Stop" → `debug_stop_session` ✅ (backend exists)
- Terminal management → All PTY commands exist ✅

### 4.3 Terminal & Editor Layout ✅
- Toggle terminal → Works correctly via TerminalState
- Toggle sidebar → Works correctly via Layout state
- Resize panels → Working resize handles

---

## 5. ACTION PLAN: Required Fixes

### Priority 1: Critical Backend Implementations

#### Fix 1: Add DevContainer Backend Stub Commands
Create placeholder commands in `src-tauri/src/remote.rs` to prevent crashes:

```rust
#[tauri::command]
pub async fn devcontainer_connect(container_id: String) -> Result<(), String> {
    Err("DevContainer support is not yet implemented".to_string())
}

#[tauri::command]
pub async fn devcontainer_start(container_id: String) -> Result<(), String> {
    Err("DevContainer support is not yet implemented".to_string())
}

// ... similar for stop, remove, save_config, build, load_config, list_features, list_templates
```

#### Fix 2: Add VS Code Command Stub
Create `src-tauri/src/extensions.rs` additions:

```rust
#[tauri::command]
pub async fn vscode_execute_builtin_command(command: String, args: Vec<serde_json::Value>) -> Result<(), String> {
    Err(format!("VS Code command '{}' is not available in Cortex", command))
}

#[tauri::command]
pub async fn vscode_execute_command(command: String, args: Vec<serde_json::Value>) -> Result<(), String> {
    Err(format!("Extension command '{}' is not available", command))
}
```

#### Fix 3: Add Workspace Edit Command
Create `src-tauri/src/fs.rs` addition:

```rust
#[tauri::command]
pub async fn apply_workspace_edit(
    uri: String,
    edits: Vec<TextEdit>,
) -> Result<(), String> {
    // Implementation using fs_write_file internally
}
```

### Priority 2: UX Improvements

#### Fix 4: Add Error Toasts for Silent Failures
Update catch handlers to show user notifications:

```typescript
// Before
invoke("unregister_window", { label }).catch(() => {});

// After  
invoke("unregister_window", { label }).catch((e) => {
    console.error("Failed to unregister window:", e);
    // Optionally show toast for critical failures
});
```

---

## 6. SUMMARY METRICS

| Category | Count | Status |
|----------|-------|--------|
| Critical Missing Commands | 12 | 🔴 Needs Fix |
| Silent Error Handlers | 4 | 🟡 Should Fix |
| Incomplete Views | 1 | 🟢 Expected (WIP) |
| Dead Navigation Links | 0 | ✅ All Good |
| Missing Event Handlers | 0 | ✅ All Good |

---

## Appendix: Full List of Missing Backend Commands

```
devcontainer_connect
devcontainer_start
devcontainer_stop
devcontainer_remove
devcontainer_save_config
devcontainer_build
devcontainer_load_config
devcontainer_list_features
devcontainer_list_templates
vscode_execute_builtin_command
vscode_execute_command
vscode_get_command_palette_items
apply_workspace_edit
```

---

*Generated by Deep Audit Tool - Cortex GUI v0.1.0*
