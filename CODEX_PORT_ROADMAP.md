# Codex → Cortex-CLI Feature Port Roadmap

This document outlines the implementation plan for porting key features from OpenAI's Codex CLI (`codex-rs`) to `cortex-cli`.

---

## Executive Summary

| Phase | Features | Timeline | Status |
|-------|----------|----------|--------|
| Phase 1 | macOS Seatbelt Sandbox Enhancement | Week 1 | Not Started |
| Phase 2 | Local Model Support, Ghost Undo, Collaboration Tools | Week 2-3 | Not Started |
| Phase 3 | Network Proxy, Backtracking UI, Enhanced Windows Sandbox | Week 4+ | Not Started |

---

## Feature Priority Summary Table

| Feature | Priority | Effort | Dependencies | Status |
|---------|----------|--------|--------------|--------|
| macOS Seatbelt Enhancement | Critical | Medium | cortex-sandbox | Not Started |
| Ollama Client Integration | High | Low | cortex-engine | Not Started |
| LMStudio Client Integration | High | Low | cortex-engine | Not Started |
| Ghost Undo Enhancement | High | Medium | cortex-ghost | Not Started |
| Collaboration Tools (spawn_agent, etc.) | High | High | cortex-engine, cortex-protocol | Not Started |
| Network Proxy | Medium | High | New crate | Not Started |
| Backtracking UI | Medium | Medium | cortex-tui | Not Started |
| Enhanced Windows Sandbox | Medium | Medium | cortex-windows-sandbox | Not Started |
| App Server Enhancements | Low | High | cortex-app-server | Not Started |

---

## Phase 1: Critical (Week 1)

### 1.1 macOS Seatbelt Sandbox Enhancement

**Current State**: 
- `cortex-sandbox/src/seatbelt.rs` - Basic implementation (444 lines)
- `cortex-engine/src/sandbox/seatbelt.rs` - Engine integration (201 lines)

**Codex Source Files**:
- `codex-rs/core/src/seatbelt.rs` (~15KB)
- `codex-rs/core/src/seatbelt_base_policy.sbpl` (base SBPL policy file)
- `codex-rs/core/src/seatbelt_network_policy.sbpl` (network policy file)

**Target Location in Cortex**:
- `cortex-sandbox/src/seatbelt.rs` (enhance existing)
- `cortex-sandbox/src/policies/` (new: store SBPL templates)
- `cortex-engine/src/sandbox/seatbelt.rs` (enhance existing)

**Key Improvements to Port**:
1. **External SBPL Policy Files**:
   - Port `seatbelt_base_policy.sbpl` as embedded policy
   - Port `seatbelt_network_policy.sbpl` for network isolation
   - Support for policy parameterization via `-DNAME=VALUE`

2. **Enhanced Writable Roots**:
   - Read-only subpath exclusions (e.g., protect `.git`, `.cortex`)
   - `require-not` clauses for fine-grained control

3. **Darwin User Cache Directory**:
   - Already partially implemented - verify completeness
   - Ensure `confstr(_CS_DARWIN_USER_CACHE_DIR)` handling

**Implementation Tasks**:
```
[ ] Create cortex-sandbox/src/policies/ directory
[ ] Port seatbelt_base_policy.sbpl with cortex branding
[ ] Port seatbelt_network_policy.sbpl
[ ] Add SBPL policy loading from embedded resources
[ ] Implement read-only subpath exclusions using require-not
[ ] Add comprehensive unit tests
[ ] Integration test with actual sandbox-exec
```

**Estimated Effort**: Medium (3-4 days)

**Test Strategy**:
- Unit tests for SBPL generation
- Integration tests on macOS with actual sandbox-exec
- Test sensitive path blocking (`.ssh`, `.aws`, etc.)
- Test writable root with exclusions

---

## Phase 2: High Value (Week 2-3)

### 2.1 Local Model Support - Ollama Client

**Current State**: Not implemented

**Codex Source Files**:
- `codex-rs/ollama/src/lib.rs` (main client ~8KB)
- `codex-rs/ollama/src/progress.rs` (progress reporters)
- `codex-rs/ollama/src/models.rs` (model types)

**Target Location in Cortex**:
- `cortex-ollama/src/` (new crate)
- `cortex-engine/src/client/ollama.rs` (integration)
- `cortex-tui/src/providers/ollama.rs` (UI integration)

**Key Features to Port**:
1. **Model Discovery**:
   - List available models via Ollama API
   - Auto-detect Ollama server URL (default: `http://localhost:11434`)

2. **Model Management**:
   - Auto-pull missing models with progress
   - TUI and CLI progress reporters for downloads

3. **Wire API Detection**:
   - Detect whether model supports Chat or Responses API
   - Automatic API selection based on capabilities

**Implementation Tasks**:
```
[ ] Create cortex-ollama crate
[ ] Implement OllamaClient with model listing
[ ] Add model pull with progress reporting
[ ] Implement wire API detection logic
[ ] Integrate with cortex-engine client system
[ ] Add provider to TUI model picker
[ ] Add --oss CLI flag support
```

**Estimated Effort**: Low-Medium (2-3 days)

**Test Strategy**:
- Mock Ollama API responses for unit tests
- Integration test with running Ollama instance (optional)
- Test model list parsing
- Test progress reporting

---

### 2.2 Local Model Support - LMStudio Client

**Current State**: Not implemented

**Codex Source Files**:
- `codex-rs/lmstudio/src/lib.rs` (main client ~6KB)
- `codex-rs/lmstudio/src/models.rs` (model discovery)
- `codex-rs/lmstudio/src/download.rs` (auto-download)

**Target Location in Cortex**:
- `cortex-lmstudio/src/` (new crate)
- `cortex-engine/src/client/lmstudio.rs` (integration)
- `cortex-tui/src/providers/lmstudio.rs` (UI integration)

**Key Features to Port**:
1. **Model Discovery**:
   - Scan local LMStudio models directory
   - Parse model metadata

2. **Auto-Download**:
   - Download missing models from LMStudio catalog
   - Background model loading

**Implementation Tasks**:
```
[ ] Create cortex-lmstudio crate
[ ] Implement local model scanning
[ ] Add model download support
[ ] Integrate with cortex-engine
[ ] Add to TUI provider picker
```

**Estimated Effort**: Low (1-2 days)

**Test Strategy**:
- Unit tests for model scanning
- Mock filesystem for testing

---

### 2.3 Ghost Snapshot/Undo System Enhancement

**Current State**: 
- `cortex-ghost/src/` exists with basic implementation
- `GhostCommitManager` with `create_ghost_commit`, `restore` functions

**Codex Source Files**:
- `codex-rs/core/src/tasks/ghost_snapshot.rs` (~3KB)
- `codex-rs/core/src/tasks/undo.rs` (~2KB)
- `codex-rs/utils/git/src/ghost_commits.rs` (~4KB)

**Target Location in Cortex**:
- `cortex-ghost/src/` (enhance existing)
- `cortex-engine/src/tasks/undo.rs` (add undo task)
- `cortex-cli/src/undo_cmd.rs` (new CLI command)

**Key Enhancements to Port**:
1. **Detached Ghost Commits**:
   - Create commits on detached HEAD (not polluting history)
   - Store commits in refs/codex/ghost namespace

2. **Preexisting Untracked File Tracking**:
   - Track files that existed before Cortex session
   - Preserve them during restore (don't delete user's files)

3. **Undo Command Integration**:
   - CLI command: `cortex undo` or `cortex rollback`
   - TUI shortcut for undo

4. **Large File/Directory Handling**:
   - Configurable thresholds for skipping large untracked items
   - Report skipped items to user

**Implementation Tasks**:
```
[ ] Add detached commit creation to cortex-ghost
[ ] Implement preexisting untracked file tracking
[ ] Add refs/cortex/ghost namespace for storing commits
[ ] Create cortex-cli/src/undo_cmd.rs
[ ] Integrate undo into TUI commands
[ ] Add configuration for thresholds
[ ] Improve GhostSnapshotReport with more details
```

**Estimated Effort**: Medium (3-4 days)

**Test Strategy**:
- Unit tests for ghost commit operations
- Integration test creating/restoring snapshots
- Test preexisting file preservation
- Test large file skipping

---

### 2.4 Enhanced Collaboration Tools

**Current State**: 
- Basic subagent handling in `cortex-engine/src/tools/handlers/subagent/`

**Codex Source Files**:
- `codex-rs/core/src/tools/handlers/collab.rs` (~15KB)
- `codex-rs/core/src/models_manager/collaboration_mode_presets.rs`
- Protocol events for collaboration

**Target Location in Cortex**:
- `cortex-engine/src/tools/handlers/collab.rs` (new)
- `cortex-protocol/src/collaboration.rs` (new types)
- `cortex-agents/src/collaboration.rs` (agent coordination)

**Key Features to Port**:
1. **Collab Tool Set**:
   - `spawn_agent` - Create a child agent with specific profile
   - `send_input` - Send message to spawned agent
   - `wait` - Wait for agent response with timeout
   - `close_agent` - Terminate spawned agent

2. **Collaboration Events**:
   - `CollabAgentSpawnBeginEvent` / `CollabAgentSpawnEndEvent`
   - `CollabAgentInteractionBeginEvent` / `CollabAgentInteractionEndEvent`
   - `CollabWaitingBeginEvent` / `CollabWaitingEndEvent`
   - `CollabCloseBeginEvent` / `CollabCloseEndEvent`

3. **Protocol Extension**:
   - Add `collaboration_mode: Option<CollaborationMode>` to UserTurn
   - Add collaboration mode presets

**Implementation Tasks**:
```
[ ] Define collaboration protocol types in cortex-protocol
[ ] Implement spawn_agent tool handler
[ ] Implement send_input tool handler
[ ] Implement wait tool handler with timeout
[ ] Implement close_agent tool handler
[ ] Add collaboration events to event system
[ ] Integrate with agent orchestrator
[ ] Add collaboration mode to TUI
```

**Estimated Effort**: High (5-7 days)

**Dependencies**:
- `cortex-protocol` types
- `cortex-engine` agent system
- `cortex-agents` registry

**Test Strategy**:
- Unit tests for each tool handler
- Integration test spawning and communicating with child agent
- Test timeout behavior
- Test cleanup on close

---

## Phase 3: Nice to Have (Week 4+)

### 3.1 Network Proxy

**Current State**: Not implemented

**Codex Source Files**:
- `codex-rs/network-proxy/src/` (entire crate ~130KB)
  - `http_proxy.rs` (22KB) - HTTP proxy implementation
  - `runtime.rs` (35KB) - Proxy runtime management
  - `policy.rs` (15KB) - Policy enforcement
  - `network_policy.rs` (7KB) - Network-specific policies
  - `config.rs` (14KB) - Configuration

**Target Location in Cortex**:
- `cortex-network-proxy/` (new crate)
- `cortex-engine/src/sandbox/network.rs` (integration)

**Key Features**:
1. HTTP/HTTPS proxy with policy enforcement
2. Network policy per-sandbox
3. Admin interface for configuration
4. Upstream proxy support

**Estimated Effort**: High (7-10 days)

**Test Strategy**:
- Unit tests for proxy logic
- Integration tests with actual network requests
- Policy enforcement tests

---

### 3.2 Backtracking UI

**Current State**: Not implemented

**Codex Source Files**:
- `codex-rs/tui/src/app_backtrack.rs` (27KB)

**Target Location in Cortex**:
- `cortex-tui/src/interactive/backtrack.rs` (new)
- `cortex-tui/src/widgets/history_navigator.rs` (new widget)

**Key Features**:
1. Navigate conversation history
2. Jump to any previous turn
3. Fork conversation from any point
4. Visual timeline of conversation

**Estimated Effort**: Medium (3-4 days)

**Test Strategy**:
- Unit tests for backtrack state management
- TUI snapshot tests

---

### 3.3 Enhanced Windows Sandbox

**Current State**: 
- `cortex-windows-sandbox/` with basic implementation

**Codex Source Files**:
- `codex-rs/windows-sandbox-rs/src/` (multiple files ~60KB)
  - `acl.rs` (22KB) - ACL management
  - `firewall.rs` - Windows firewall integration
  - `identity.rs` - Sandbox identity management
  - `dpapi.rs` - Data Protection API
  - `elevated_impl.rs` - Elevated privilege handling

**Target Location in Cortex**:
- `cortex-windows-sandbox/src/acl.rs` (new)
- `cortex-windows-sandbox/src/firewall.rs` (new)
- `cortex-windows-sandbox/src/identity.rs` (new)

**Key Enhancements**:
1. Full ACL management for file permissions
2. Windows Firewall integration for network isolation
3. Sandbox user identity management
4. DPAPI integration for secure credential storage

**Estimated Effort**: Medium (4-5 days)

**Test Strategy**:
- Unit tests (mocked Windows APIs)
- Integration tests on Windows

---

### 3.4 App Server Enhancements

**Current State**:
- `cortex-app-server/` with basic implementation

**Codex Source Files**:
- `codex-rs/app-server/src/codex_message_processor.rs` (181KB!)
- `codex-rs/app-server/src/bespoke_event_handling.rs` (93KB)
- `codex-rs/app-server-protocol/src/` (protocol types)

**Target Location in Cortex**:
- `cortex-app-server/` (enhance existing)

**Key Enhancements**:
1. Thread fork/rollback support
2. Fuzzy file search API
3. Enhanced OAuth flow for MCP servers
4. Feedback upload system
5. Full config read/write API

**Estimated Effort**: High (7-10 days)

**Note**: This is the largest porting effort. Consider selective porting of most-needed features rather than full port.

**Test Strategy**:
- Protocol conformance tests
- Integration tests with VS Code extension

---

## Implementation Guidelines

### Code Style

Follow existing cortex-cli patterns:
- Use `thiserror` for error types
- Use `tracing` for logging
- Async/await with tokio
- Config via `config.rs` patterns

### Crate Creation Checklist

For new crates:
```
[ ] Create Cargo.toml with appropriate dependencies
[ ] Add to workspace in root Cargo.toml
[ ] Create src/lib.rs with module exports
[ ] Add error types
[ ] Add unit tests
[ ] Update CHANGELOG.md
```

### Integration Checklist

For integrating features:
```
[ ] Add feature flag to cortex-experimental if needed
[ ] Update cortex-engine for core integration
[ ] Update cortex-tui for UI integration
[ ] Update cortex-cli for CLI integration
[ ] Add configuration options
[ ] Add documentation
[ ] Add integration tests
```

---

## Dependencies & Order

```
Phase 1:
  └── Seatbelt Enhancement (independent)

Phase 2:
  ├── Ollama Client (independent)
  ├── LMStudio Client (independent)
  ├── Ghost Undo Enhancement (depends on: cortex-ghost)
  └── Collaboration Tools (depends on: cortex-protocol, cortex-engine)

Phase 3:
  ├── Network Proxy (depends on: Phase 1 sandbox)
  ├── Backtracking UI (depends on: cortex-tui)
  ├── Windows Sandbox Enhancement (independent)
  └── App Server (depends on: Phase 2 features)
```

---

## Risk Assessment

| Feature | Risk Level | Mitigation |
|---------|-----------|------------|
| Seatbelt | Low | Already have working implementation |
| Ollama | Low | Well-documented API |
| LMStudio | Low | Similar to Ollama |
| Ghost Undo | Medium | Git operations can fail on edge cases |
| Collaboration | Medium | Complex agent coordination |
| Network Proxy | High | Complex async networking, security critical |
| Backtracking | Low | UI-only changes |
| Windows Sandbox | Medium | Windows API complexity |
| App Server | High | Massive codebase, compatibility concerns |

---

## Success Metrics

### Phase 1 Complete When:
- [ ] macOS Seatbelt passes all security tests
- [ ] SBPL policies properly block sensitive paths
- [ ] Integration tests pass on macOS

### Phase 2 Complete When:
- [ ] Ollama models can be listed and used
- [ ] LMStudio models can be discovered
- [ ] `cortex undo` command works
- [ ] Spawn/wait/close agent cycle works

### Phase 3 Complete When:
- [ ] Network proxy enforces policies
- [ ] Backtracking UI allows conversation navigation
- [ ] Windows sandbox has enhanced isolation
- [ ] VS Code extension has full feature parity

---

*Document Version: 1.0*
*Created: 2026-01-27*
*Source Analysis: CODEX_ANALYSIS.md, CODEX_MODULES_ANALYSIS.md, CODEX_VS_CORTEX.md*
