# Codex vs Cortex-CLI Feature Comparison

This document compares the OpenAI Codex codebase (`codex-rs`) with `cortex-cli` to identify features that are **missing from cortex-cli** and potential features to port.

---

## Executive Summary

| Category | Codex Features | Cortex-CLI Status |
|----------|---------------|-------------------|
| **Core/Engine** | Advanced features like ThreadManager, collaboration modes | Partial implementation |
| **TUI** | Mature chat widgets, backtracking, pagers | Simpler implementation |
| **Sandboxing** | macOS Seatbelt, comprehensive Windows sandbox | Windows sandbox only |
| **Protocol** | Rich event types, collaboration modes | Simpler protocol |
| **Integrations** | Ollama, LMStudio, ChatGPT connectors | Missing native support |
| **Network** | Network proxy with policy enforcement | Not implemented |
| **App Server** | Full JSON-RPC server for VS Code integration | Basic app server |

---

## 1. Features MISSING from Cortex-CLI

### 1.1 Core/Engine Layer

#### **ThreadManager System**
- **Location in Codex**: `core/src/thread_manager.rs`
- **Status in Cortex**: Missing
- **Description**: Advanced thread/conversation management that maintains multiple conversations in memory, supports forking, resuming, and collaboration between agents.
- **Key Features**:
  - Thread lifecycle management (create, resume, fork)
  - In-memory thread caching
  - Thread event broadcasting
  - Integration with ModelsManager and SkillsManager

#### **Collaboration Modes / Collab Tools**
- **Location in Codex**: `core/src/tools/handlers/collab.rs`, `core/src/models_manager/collaboration_mode_presets.rs`
- **Status in Cortex**: Basic subagent handling only
- **Description**: Full multi-agent collaboration system with:
  - `spawn_agent` - Create child agents
  - `send_input` - Send messages to spawned agents
  - `wait` - Wait for agent responses with timeout
  - `close_agent` - Terminate spawned agents
- **Missing Events**:
  - `CollabAgentSpawnBeginEvent`/`EndEvent`
  - `CollabAgentInteractionBeginEvent`/`EndEvent`
  - `CollabWaitingBeginEvent`/`EndEvent`
  - `CollabCloseBeginEvent`/`EndEvent`

#### **Ghost Snapshot System**
- **Location in Codex**: `core/src/tasks/ghost_snapshot.rs`, `core/src/config/mod.rs`
- **Status in Cortex**: Basic snapshot in `cortex-engine/src/git_snapshot.rs`
- **Description**: Background git commit system for undo functionality without polluting history. Creates "ghost commits" that can be used for undo/redo without affecting the main git timeline.

#### **Remote Compact Task**
- **Location in Codex**: `core/src/compact_remote.rs`
- **Status in Cortex**: Only local compact in `cortex-engine/src/compact.rs`
- **Description**: Offloads conversation compaction to a remote service for expensive operations.

#### **User Shell Command Handler**
- **Location in Codex**: `core/src/tasks/user_shell.rs`, `core/src/user_shell_command.rs`
- **Status in Cortex**: Missing
- **Description**: Handles `!cmd` syntax for direct shell commands from the user input.

### 1.2 Sandbox Implementations

#### **macOS Seatbelt Sandbox** ⚠️ HIGH PRIORITY
- **Location in Codex**: `core/src/seatbelt.rs`, `core/src/seatbelt_base_policy.sbpl`, `core/src/seatbelt_network_policy.sbpl`
- **Status in Cortex**: **COMPLETELY MISSING**
- **Description**: Full macOS sandbox using Apple's sandbox-exec (Seatbelt) with:
  - File write policies with writable roots
  - Network policy enforcement
  - Read-only subpath exclusions
  - Environment variable passing
- **Impact**: macOS users have no proper sandboxing

#### **Enhanced Windows Sandbox**
- **Location in Codex**: `windows-sandbox-rs/src/`
- **Status in Cortex**: Partial in `cortex-windows-sandbox/src/`
- **Missing in Cortex**:
  - `acl.rs` (22KB) - Full ACL management
  - `firewall.rs` - Windows firewall integration
  - `hide_users.rs` - User hiding for sandbox isolation
  - `identity.rs` - Sandbox identity management
  - `dpapi.rs` - Data Protection API integration
  - `elevated_impl.rs` - Elevated privilege handling
  - `cwd_junction.rs` - Junction point management
  - `setup_orchestrator.rs` - Multi-step setup orchestration

#### **Linux Sandbox Enhancements**
- **Location in Codex**: `linux-sandbox/src/`
- **Status in Cortex**: Basic in `cortex-linux-sandbox/src/`
- **Missing**:
  - Enhanced Landlock implementation (5.5KB vs 2.4KB)
  - More comprehensive mount handling (12KB vs 5.3KB)

### 1.3 Model Provider Integrations

#### **Ollama Client** ⚠️ MEDIUM PRIORITY
- **Location in Codex**: `ollama/src/`
- **Status in Cortex**: **NOT IMPLEMENTED**
- **Features**:
  - Model discovery and listing
  - Auto-pull missing models with progress reporting
  - Wire API detection (Chat vs Responses)
  - TUI and CLI progress reporters

#### **LMStudio Client**
- **Location in Codex**: `lmstudio/src/`
- **Status in Cortex**: **NOT IMPLEMENTED**
- **Features**:
  - Model discovery
  - Auto-download missing models
  - Background model loading

#### **ChatGPT Connectors**
- **Location in Codex**: `chatgpt/src/`
- **Status in Cortex**: **NOT IMPLEMENTED**
- **Features**:
  - `apply_command` module
  - `chatgpt_client` for direct ChatGPT integration
  - `chatgpt_token` management
  - `get_task` functionality

### 1.4 Network & Security

#### **Network Proxy** ⚠️ HIGH PRIORITY
- **Location in Codex**: `network-proxy/src/`
- **Status in Cortex**: **NOT IMPLEMENTED**
- **Files**: 13 source files (~130KB total)
- **Features**:
  - HTTP/HTTPS proxy with policy enforcement
  - Network policy per-sandbox
  - Admin interface
  - State management
  - Upstream proxy support
- **Key Files**:
  - `http_proxy.rs` (22KB) - HTTP proxy implementation
  - `runtime.rs` (35KB) - Proxy runtime
  - `policy.rs` (15KB) - Policy enforcement
  - `network_policy.rs` (7KB) - Network-specific policies
  - `config.rs` (14KB) - Proxy configuration

### 1.5 App Server / VS Code Integration

#### **Full App Server Protocol**
- **Location in Codex**: `app-server/src/`, `app-server-protocol/src/`
- **Status in Cortex**: Basic in `cortex-app-server/`
- **Missing Capabilities**:
  - `bespoke_event_handling.rs` (93KB)
  - `codex_message_processor.rs` (181KB)
  - Thread forking and rollback
  - Fuzzy file search API
  - Full OAuth login flow for MCP servers
  - Feedback upload system
  - Config read/write API
  - Command execution API

### 1.6 TUI Features

#### **Advanced Chat Widget**
- **Location in Codex**: `tui/src/chatwidget.rs` (221KB), `tui/src/chatwidget/` module
- **Status in Cortex**: Simpler implementation
- **Missing**:
  - Full markdown streaming (`markdown_stream.rs` - 24KB)
  - Advanced diff rendering (`diff_render.rs` - 25KB)
  - Live text wrapping (`live_wrap.rs` - 10KB)
  - External editor integration (`external_editor.rs` - 5KB)

#### **Backtracking System**
- **Location in Codex**: `tui/src/app_backtrack.rs` (27KB)
- **Status in Cortex**: **NOT IMPLEMENTED**
- **Description**: Allows users to backtrack in conversation history.

#### **Pager Overlay**
- **Location in Codex**: `tui/src/pager_overlay.rs` (47KB)
- **Status in Cortex**: Missing
- **Description**: Full-screen pager for long content.

#### **Resume Picker**
- **Location in Codex**: `tui/src/resume_picker.rs` (59KB)
- **Status in Cortex**: Basic implementation
- **Description**: UI for selecting sessions to resume.

#### **Model Migration UI**
- **Location in Codex**: `tui/src/model_migration.rs` (19KB)
- **Status in Cortex**: Missing
- **Description**: UI for migrating between model versions.

### 1.7 Protocol Features

#### **CollaborationMode Support**
- **Location in Codex**: `protocol/src/protocol.rs`
- **Status in Cortex**: Missing from protocol
- **Missing Fields in UserTurn**:
  - `collaboration_mode: Option<CollaborationMode>`
  - `personality: Option<Personality>`

#### **RolloutItem Events**
- **Location in Codex**: `protocol/src/protocol.rs`
- **Status in Cortex**: Partial
- **Missing Events**:
  - `CollabAgentSpawn*` events
  - `CollabAgentInteraction*` events
  - `DeprecationNoticeEvent`
  - `BackgroundEventEvent`

#### **Custom Prompts System**
- **Location in Codex**: `protocol/src/custom_prompts.rs`, `core/src/custom_prompts.rs`
- **Status in Cortex**: Missing
- **Description**: User-definable custom prompts system.

### 1.8 Additional Missing Features

#### **MCP Resource Templates**
- **Location in Codex**: `core/src/tools/handlers/mcp_resource.rs` (25KB)
- **Status in Cortex**: Basic MCP handling
- **Features**: Full MCP resource and resource template support.

#### **Responses API Proxy**
- **Location in Codex**: `responses-api-proxy/src/`
- **Status in Cortex**: Missing
- **Description**: Proxy for OpenAI Responses API.

#### **Backend Client**
- **Location in Codex**: `backend-client/`
- **Status in Cortex**: Missing
- **Description**: Client for Codex backend services.

#### **Cloud Tasks**
- **Location in Codex**: `cloud-tasks/`, `cloud-tasks-client/`
- **Status in Cortex**: Missing
- **Description**: Cloud task queue integration.

---

## 2. Features in Both (Different Implementation)

### 2.1 Tool Registry

| Aspect | Codex | Cortex-CLI |
|--------|-------|------------|
| File Size | `spec.rs` (97KB) | `registry.rs` (84KB) |
| Tool Types | Shell, ApplyPatch, Collab, Grep, MCP | Shell, Patch, Grep, Browser, Image, LSP |
| Unique to Codex | Collab tools, MCP resources | - |
| Unique to Cortex | Browser automation, Transcribe, YouTube, Image gen, LSP integration | - |

### 2.2 Exec Policy

| Aspect | Codex | Cortex-CLI |
|--------|-------|------------|
| Location | `core/src/exec_policy.rs` (47KB) | `cortex-execpolicy/` |
| Features | Legacy support, amendments | Basic policy |

### 2.3 Session Management

| Aspect | Codex | Cortex-CLI |
|--------|-------|------------|
| File | `codex.rs` (192KB) | `session.rs` (72KB) |
| Threading | Multi-thread via ThreadManager | Single session |
| Collaboration | Full agent spawning | Basic |

---

## 3. Recommended Features to Port (Prioritized)

### Priority 1 - Critical

1. **macOS Seatbelt Sandbox**
   - Impact: macOS users have no sandboxing
   - Effort: Medium (well-documented seatbelt policies)
   - Files: `seatbelt.rs`, `*.sbpl`

2. **Network Proxy**
   - Impact: No network isolation for sandboxed commands
   - Effort: High (complex proxy implementation)
   - Files: Entire `network-proxy/` crate

### Priority 2 - High Value

3. **Ollama/LMStudio Integrations**
   - Impact: No local model support
   - Effort: Low-Medium
   - Files: `ollama/`, `lmstudio/`

4. **ThreadManager System**
   - Impact: Limited session management
   - Effort: High
   - Files: `thread_manager.rs`

5. **Collaboration Tools**
   - Impact: No multi-agent workflows
   - Effort: Medium-High
   - Files: `collab.rs`, collab events

### Priority 3 - Nice to Have

6. **Ghost Snapshot System**
   - Impact: Better undo UX
   - Effort: Medium
   - Files: `ghost_snapshot.rs`

7. **Backtracking UI**
   - Impact: Better conversation navigation
   - Effort: Medium
   - Files: `app_backtrack.rs`

8. **Enhanced Windows Sandbox**
   - Impact: Better Windows isolation
   - Effort: Medium
   - Files: Multiple from `windows-sandbox-rs/`

9. **App Server Enhancements**
   - Impact: Better VS Code integration
   - Effort: High
   - Files: `bespoke_event_handling.rs`, `codex_message_processor.rs`

---

## 4. Summary Statistics

| Metric | Codex | Cortex-CLI |
|--------|-------|------------|
| Core/Engine src files | ~70 | ~100 |
| TUI src files | ~60 | ~20 |
| Protocol types | ~200 events | ~100 events |
| Sandbox platforms | 3 (Win/Mac/Linux) | 2 (Win/Linux) |
| Model providers | 3+ (OpenAI, Ollama, LMStudio) | 1 (OpenAI) |
| Network proxy | Yes | No |
| Multi-agent collab | Yes | Basic |

---

## 5. Appendix: File Size Comparison

### Largest Codex Files Not in Cortex

1. `chatwidget.rs` - 221KB (TUI chat widget)
2. `codex.rs` - 192KB (main session)
3. `codex_message_processor.rs` - 181KB (app server)
4. `config/mod.rs` - 165KB (configuration)
5. `spec.rs` - 97KB (tool specs)
6. `bespoke_event_handling.rs` - 93KB (app server events)
7. `protocol.rs` - 91KB (protocol definitions)
8. `parse_command.rs` - 89KB (command parsing)
9. `skills/loader.rs` - 60KB (skill loading)
10. `resume_picker.rs` - 59KB (TUI resume UI)

---

*Generated: 2026-01-27*
*Codex Path: `C:\Users\Hi\Documents\orion_backup\orion_code\codex\codex-rs`*
*Cortex-CLI Path: `C:\Users\Hi\Documents\cortex-cli`*
