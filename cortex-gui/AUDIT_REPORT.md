# Deep Audit Report: cortex-gui IDE

## Executive Summary

This audit identified several "Action Gaps" in the cortex-gui IDE where UI elements imply functionality that is missing, broken, or unlinked to the backend. The most significant findings are **49 missing backend commands** that are invoked from the frontend but have no corresponding Tauri command handler.

---

## 1. Critical Failures: Buttons/Elements with No Backend Implementation

### 1.1 Missing Tauri Command Handlers (49 commands)

The following `invoke()` calls in the frontend have **no matching `#[tauri::command]` handler** in the backend:

| Command | File Location | Impact |
|---------|--------------|--------|
| `ai_cancel_stream` | AIContext.tsx:636 | AI streaming cannot be cancelled |
| `apply_workspace_edit` | editor/RenameWidget.tsx:527,603 | Code refactoring/rename fails silently |
| `browser_create` | pages/Session.tsx:115 | Embedded browser creation fails |
| `browser_destroy` | pages/Session.tsx:167 | Browser cleanup fails |
| `browser_navigate` | pages/Session.tsx:185 | Browser navigation broken |
| `browser_back/forward/reload` | pages/Session.tsx:203-221 | Browser controls non-functional |
| `browser_set_bounds` | pages/Session.tsx:144 | Browser positioning fails |
| `debug_disconnect` | DebugContext.tsx:2239 | Debug session disconnect fails |
| `debug_step_into_target` | DebugContext.tsx:3822 | Step into target debugging broken |
| `debug_terminate` | DebugContext.tsx:2234 | Debug termination fails |
| `devcontainer_*` | RemoteContext.tsx | All DevContainer operations fail |
| `download_and_install_update` | AutoUpdateContext.tsx:289 | Auto-update cannot install |
| `fs_create_dir` | tasks/TasksJsonEditor.tsx:274 | Task directory creation fails |
| `git_branch_rename` | MultiRepoContext.tsx:1195 | Branch renaming fails |
| `git_clean` | MultiRepoContext.tsx:1245 | Git clean operation fails |
| `git_create_branch_from_tag` | tauri-api.ts:1328 | Branch from tag creation fails |
| `git_remote_add/remove/rename` | MultiRepoContext.tsx | Remote management fails |
| `git_reset_soft` | MultiRepoContext.tsx:1181 | Soft reset fails |
| `git_stage_lines` | MultiRepoContext.tsx:1213 | Line staging fails |
| `git_tag_delete/push/push_all` | tauri-api.ts | Tag operations fail |
| `git_unstage_lines` | MultiRepoContext.tsx:1231 | Line unstaging fails |
| `notebook_*` | NotebookContext.tsx | All notebook kernel operations fail |
| `profiles_save` | ProfilesContext.tsx:291 | Profile saving fails |
| `remote_forward_port` | RemoteContext.tsx:603 | Port forwarding fails |
| `remote_stop_forward` | RemoteContext.tsx:639 | Port forward stop fails |
| `rules_save_file` | RulesLibraryContext.tsx:530 | Rules saving fails |
| `search_replace_*` | SearchContext.tsx | Search & replace operations fail |
| `shell_open` | TerminalLinkProvider.tsx:288 | Shell file opening fails |
| `ssh_delete/save_profile` | SSHContext.tsx | SSH profile management fails |
| `tasks_run_task` | DebugContext.tsx | Pre/post debug task execution fails |
| `terminate_cortex_process` | ProcessExplorer.tsx:910 | Process termination fails |
| `testing_stop` | TestingContext.tsx:697 | Test stopping fails |
| `tunnel_close` | RemoteContext.tsx:903 | Tunnel closure fails |
| `update_extension` | ExtensionsContext.tsx:858 | Extension update fails |
| `vscode_execute_*` | CommandContext.tsx | VS Code command execution fails |

### 1.2 Empty Action Handlers

**File: DiagnosticsPanel.tsx:409**
```typescript
action: () => {},  // Divider item - acceptable, but should be marked
```

**File: OpenWithMenu.tsx:691**
```typescript
action: () => {},  // Separator item - acceptable, but should be marked
```

---

## 2. Broken Bridges: Frontend/Backend Signature Mismatches

### 2.1 Inconsistent Command Names

| Frontend Invoke | Backend Command | Issue |
|-----------------|-----------------|-------|
| `fs_create_dir` | `fs_create_directory` | Name mismatch |
| `git_tag_delete` | `git_delete_tag` | Name mismatch |
| `git_tag_push` | `git_push_tag` | Name mismatch |
| `testing_stop` | `testing_stop_watch` | Incomplete implementation |

### 2.2 Parameter Mismatches to Verify

Several commands have similar names but may have parameter type mismatches:
- `git_stage_lines` vs `git_stage_hunk` (different granularity)
- `git_unstage_lines` vs `git_unstage_hunk` (different granularity)

---

## 3. UX Improvements: Missing Feedback

### 3.1 Missing Loading States

| Component | Issue |
|-----------|-------|
| `AutoUpdateContext.tsx` | `download_and_install_update` has no progress indicator |
| `ExtensionsContext.tsx` | Extension installation lacks progress |
| `MultiRepoContext.tsx` | Git operations (fetch, push, pull) need loading states |
| `NotebookContext.tsx` | Kernel operations should show activity |

### 3.2 Silent Error Handling

Multiple components catch errors but don't propagate them to the user:

**Pattern found in multiple files:**
```typescript
.catch((e) => {
  console.error("Operation failed:", e);
  // No user notification!
});
```

**Files with silent failures:**
- `MenuBar.tsx:294` - Window creation failure silent
- `FileExplorer.tsx:1771` - Watch directory unwatch failure silent
- `DebugContext.tsx:1596` - Post-debug task failure silent
- `ExtensionsContext.tsx` - Multiple extension operations fail silently

### 3.3 Placeholder/Unimplemented Features

**CollabContext.tsx:1025-1068** - Audio/Video calls marked as placeholder:
```typescript
// Placeholder: In a real implementation, this would initialize WebRTC
collabLogger.debug("Audio call starting - placeholder implementation");
```

---

## 4. Navigation & UI Integrity

### 4.1 Activity Bar Items

All activity bar items (`ActivityBar.tsx`) have proper `onClick` handlers wired to view switching. The following views are properly connected:
- Explorer ✅
- Search ✅
- Source Control ✅
- Debug ✅
- Extensions ✅
- Agents ✅
- Factory ✅
- Testing ✅
- Remote ✅

### 4.2 Menu Bar Actions

The `MenuBar.tsx` component has comprehensive menu items with proper actions. Notable working implementations:
- File operations (Open, Save, Close)
- Edit operations (Undo, Redo, Cut, Copy, Paste)
- View toggles (Sidebar, Terminal, Chat)

---

## 5. Action Plan

### 5.1 Critical Priority (Missing Commands)

1. **Add browser commands** in `src-tauri/src/browser.rs`:
   ```rust
   #[tauri::command]
   async fn browser_create(...) -> Result<...> { ... }
   #[tauri::command]
   async fn browser_navigate(...) -> Result<...> { ... }
   // etc.
   ```

2. **Add search/replace commands** in `src-tauri/src/` (new module):
   ```rust
   #[tauri::command]
   async fn search_replace_all(...) -> Result<...> { ... }
   #[tauri::command]
   async fn search_replace_in_file(...) -> Result<...> { ... }
   ```

3. **Fix command name mismatches** by either:
   - Updating frontend to use correct backend names
   - Or adding aliases in backend

### 5.2 High Priority (UX)

1. **Add toast notifications for errors** - Create a utility:
   ```typescript
   export function showErrorToast(message: string, details?: string) {
     notifications.show({ type: "error", title: message, body: details });
   }
   ```

2. **Replace silent catches** with user feedback:
   ```typescript
   .catch((e) => {
     showErrorToast("Operation failed", e.message);
   });
   ```

3. **Add loading states** to long-running operations using the `ActivityIndicator` component.

### 5.3 Medium Priority (Consistency)

1. **Standardize command naming** - All commands should follow pattern: `{module}_{action}`
2. **Add TypeScript types** for all Tauri invoke parameters
3. **Document placeholder features** with clear "Coming Soon" UI indicators

---

## 6. Files Requiring Immediate Attention

1. **`src-tauri/src/lib.rs`** - Register missing commands
2. **`src/context/SearchContext.tsx`** - Replace/search implementation
3. **`src/pages/Session.tsx`** - Browser integration
4. **`src/context/NotebookContext.tsx`** - Kernel management
5. **`src/context/RemoteContext.tsx`** - DevContainer and tunnel support

---

## Appendix: Full List of Frontend Invoke Commands

Total unique invoke commands found in frontend: **214**
Backend commands registered: **500+** (including internal functions)
**Missing commands: 49**

The audit was performed on:
- Date: 2026-01-27
- Commit: 30beef7
- Branch: master
