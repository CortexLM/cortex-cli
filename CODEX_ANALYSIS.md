# Codex CLI - Comprehensive Architecture Analysis

This document provides a detailed inventory of features, capabilities, and architectural patterns found in OpenAI's Codex CLI codebase.

## Table of Contents

1. [Project Structure](#project-structure)
2. [Core CLI Commands](#core-cli-commands)
3. [Agent System & Tools](#agent-system--tools)
4. [TUI Features](#tui-features)
5. [Security & Sandboxing](#security--sandboxing)
6. [Protocol & API](#protocol--api)
7. [Configuration Management](#configuration-management)
8. [Model Context Protocol (MCP)](#model-context-protocol-mcp)
9. [Skills System](#skills-system)
10. [Unique Features](#unique-features)
11. [Key Code Patterns](#key-code-patterns)

---

## Project Structure

```
codex/
├── codex-rs/                    # Main Rust implementation
│   ├── cli/                     # CLI multitool entry point
│   ├── core/                    # Core business logic library
│   ├── tui/                     # Terminal UI (Ratatui-based)
│   ├── exec/                    # Headless/non-interactive execution
│   ├── app-server/              # JSON-RPC server for IDE extensions
│   ├── app-server-protocol/     # Protocol types/schemas for app-server
│   ├── mcp-server/              # MCP server implementation
│   ├── protocol/                # Core protocol types
│   ├── linux-sandbox/           # Linux Landlock+seccomp sandbox
│   ├── windows-sandbox-rs/      # Windows restricted token sandbox
│   ├── execpolicy/              # Starlark-based execution policy
│   ├── rmcp-client/             # MCP client implementation
│   └── utils/                   # Utility crates (git, cache, image, etc.)
├── codex-cli/                   # Legacy TypeScript CLI (deprecated)
├── docs/                        # Documentation
├── sdk/                         # SDKs
└── shell-tool-mcp/              # Shell tool MCP server
```

### Key Crates

| Crate | Purpose |
|-------|---------|
| `codex-core` | Central business logic, agent orchestration, configuration |
| `codex-tui` | Fullscreen terminal UI with Ratatui |
| `codex-exec` | Non-interactive/headless CLI execution |
| `codex-cli` | CLI multitool dispatcher |
| `codex-app-server` | JSON-RPC server for VS Code extension |
| `codex-protocol` | Shared protocol types (events, models, config) |
| `codex-mcp-server` | MCP server mode |
| `codex-linux-sandbox` | Landlock/seccomp sandboxing |

---

## Core CLI Commands

### Main Entry Points

```
codex                           # Interactive TUI (default)
codex exec PROMPT               # Non-interactive execution
codex review                    # Code review mode
```

### Session Management

```
codex resume [SESSION_ID]       # Resume previous session
codex resume --last             # Resume most recent session
codex fork [SESSION_ID]         # Fork from previous session
```

### Authentication

```
codex login                     # Sign in with ChatGPT
codex login --with-api-key      # Use API key (piped from stdin)
codex login --device-auth       # Device code flow
codex login status              # Show login status
codex logout                    # Remove credentials
```

### MCP Management

```
codex mcp                       # Manage MCP servers
codex mcp add                   # Add MCP server
codex mcp list                  # List configured servers
codex mcp get                   # Get server details
codex mcp remove                # Remove server
codex mcp-server                # Run Codex as MCP server
```

### Sandbox Testing

```
codex sandbox macos [CMD]       # Test macOS Seatbelt sandbox
codex sandbox linux [CMD]       # Test Linux Landlock sandbox
codex sandbox windows [CMD]     # Test Windows restricted token
```

### Other Commands

```
codex apply                     # Apply latest diff as git patch
codex cloud                     # Browse Codex Cloud tasks
codex completion SHELL          # Generate shell completions
codex features list             # List feature flags
codex app-server                # Run app server for IDE extensions
```

### CLI Flags (Common)

| Flag | Description |
|------|-------------|
| `-m, --model` | Select model (e.g., gpt-5.1-codex) |
| `-p, --profile` | Use named config profile |
| `-s, --sandbox` | Set sandbox mode (read-only, workspace-write, danger-full-access) |
| `--ask-for-approval` | Approval policy (unless-trusted, never, on-request) |
| `--full-auto` | Enable workspace-write + never-ask mode |
| `--oss` | Use local OSS model (Ollama/LMStudio) |
| `-C, --cwd` | Set working directory |
| `-c KEY=VALUE` | Override config values |
| `--enable/--disable FEATURE` | Toggle feature flags |

---

## Agent System & Tools

### Tool Architecture

```
codex-core/src/tools/
├── mod.rs                      # Tool output formatting
├── context/                    # Execution context management
├── events/                     # Tool event handling
├── handlers/                   # Tool-specific handlers
├── orchestrator/               # Tool execution orchestration
├── parallel/                   # Parallel tool execution
├── registry/                   # Tool registration
├── router/                     # Tool routing (ToolRouter)
├── runtimes/                   # Tool runtime environments
├── sandboxing/                 # Tool sandboxing integration
└── spec/                       # Tool specifications
```

### Built-in Tools

1. **Shell Tool** - Execute shell commands with sandbox enforcement
2. **Apply Patch Tool** - Apply file edits as structured patches
3. **Web Search Tool** - Web search capabilities (cached/live modes)
4. **View Image Tool** - Attach local images to context
5. **Plan Tool** - Structured planning capabilities

### Tool Execution Flow

```
User Input → ToolRouter → Handler Selection → Sandbox Transform → 
CommandSpec → ExecEnv → Execute → Output Formatting → Response
```

### Tool Output Formatting

- Structured JSON output with metadata (exit code, duration)
- Truncation policies for large outputs
- Telemetry preview limits (2KB, 64 lines max)

---

## TUI Features

### Architecture

The TUI is built with [Ratatui](https://ratatui.rs/) and uses an event-driven architecture.

```
codex-tui/src/
├── app.rs                      # Main application state (121K+ lines!)
├── chatwidget.rs               # Chat widget (221K+ lines!)
├── history_cell.rs             # History rendering
├── bottom_pane/                # Input area components
│   ├── chat_composer.rs        # Message composition
│   └── paste_burst.rs          # Paste detection
├── onboarding/                 # Setup flows
├── status/                     # Status indicators
└── render/                     # Rendering utilities
```

### Key TUI Features

1. **Chat Composer** - Advanced input with:
   - Slash commands (`/help`, `/review`, `/prompts`, etc.)
   - File/skill autocomplete
   - Paste burst detection (handles non-bracketed paste)
   - Multi-line editing
   - Image attachment support

2. **Diff Rendering** - Side-by-side diff display for file changes

3. **Markdown Rendering** - Full markdown with syntax highlighting

4. **Status Indicators** - Real-time status display

5. **Shimmer Effects** - Animated loading states

6. **Pager Overlay** - Scrollable content overlay

7. **Session Resume/Fork Picker** - Browse and select past sessions

8. **Model Migration** - Smooth model switching prompts

### Alternate Screen Modes

```toml
[tui]
alternate_screen = "auto"  # auto, always, never
```

### TUI Style Guide

- **Headers**: Bold
- **Primary text**: Default
- **Secondary text**: Dim
- **Colors**: Cyan (tips/status), Green (success), Red (errors), Magenta (Codex branding)
- Avoid: custom colors, black/white, blue/yellow

### Notification System

- OSC 9 terminal notifications
- Windows toast notifications (under WSL)
- Custom notify hook (external command)

---

## Security & Sandboxing

### Sandbox Types

| Platform | Implementation | Key Features |
|----------|----------------|--------------|
| macOS | Seatbelt (`sandbox-exec`) | Process-level isolation, network control |
| Linux | Landlock + seccomp | File access restrictions, syscall filtering |
| Windows | Restricted Token | Process token restrictions (experimental) |

### Sandbox Policies

```rust
enum SandboxPolicy {
    ReadOnly,                    // No writes allowed
    WorkspaceWrite {            // Write only to specified roots
        writable_roots: Vec<PathBuf>,
        network_access: bool,
        exclude_tmpdir_env_var: bool,
        exclude_slash_tmp: bool,
    },
    ExternalSandbox { ... },     // Running inside external sandbox
    DangerFullAccess,           // No restrictions
}
```

### Execution Policy (execpolicy)

Starlark-based policy engine for fine-grained command approval:

```starlark
# Example policy
def check_command(cmd):
    if cmd.program == "rm" and "-rf" in cmd.args:
        return deny("dangerous rm command")
    return allow()
```

### Sandbox Transform Flow

```
CommandSpec → SandboxManager.transform() → ExecEnv → Execute
                    ↓
    [Add env vars, wrap command, set permissions]
```

### Environment Variables

- `CODEX_SANDBOX_NETWORK_DISABLED=1` - Network disabled
- `CODEX_SANDBOX=seatbelt` - Running under Seatbelt

---

## Protocol & API

### Protocol Crate Structure

```
codex-protocol/src/
├── protocol.rs                 # Core events and operations
├── models.rs                   # Data models
├── config_types.rs             # Configuration types
├── approvals.rs                # Approval system types
├── user_input.rs               # User input types
└── openai_models.rs            # OpenAI-specific models
```

### Core Protocol Types

#### Operations (Op)

```rust
enum Op {
    UserTurn { items, cwd, approval_policy, sandbox_policy, ... },
    Interrupt,
    Shutdown,
    Review { review_request },
    ResolveElicitation { ... },
    // ... more
}
```

#### Events (EventMsg)

```rust
enum EventMsg {
    TurnStarted(TurnStartedEvent),
    TurnCompleted(TurnCompletedEvent),
    AgentMessage { ... },
    AgentReasoning { ... },
    ExecCommand { ... },
    Error(ErrorEvent),
    ShutdownComplete,
    // ... 30+ event types
}
```

### App Server Protocol

JSON-RPC 2.0 over stdio for IDE integration:

#### Thread Operations
- `thread/start` - Create new conversation
- `thread/resume` - Continue existing conversation
- `thread/fork` - Branch from existing conversation
- `thread/list` - Page through stored conversations
- `thread/archive` - Archive a conversation
- `thread/rollback` - Undo last N turns

#### Turn Operations
- `turn/start` - Send user input
- `turn/interrupt` - Cancel in-flight turn

#### Other Operations
- `review/start` - Start code review
- `model/list` - List available models
- `skills/list` - List available skills
- `config/read` - Read effective config
- `feedback/upload` - Submit feedback

### Wire APIs

```rust
enum WireApi {
    Responses,          // Standard responses API
    ResponsesWebsocket, // WebSocket-based streaming
    Chat,               // Chat completions API
}
```

---

## Configuration Management

### Config File Locations

```
~/.codex/config.toml           # User config
~/.codex/instructions.md       # User instructions
.codex/config.toml             # Project config (in repo)
.codex/AGENTS.md               # Project instructions
/etc/codex/config.toml         # System config (Unix)
```

### Config Layer Stack

Configuration is merged from multiple layers with precedence:

1. CLI flags (`-c key=value`)
2. Session flags
3. Project config (`.codex/config.toml`)
4. User config (`~/.codex/config.toml`)
5. System config (`/etc/codex/config.toml`)
6. MDM (managed device config)

### Key Config Sections

```toml
# Model settings
model = "gpt-5.1-codex"
model_provider = "openai"
model_reasoning_effort = "medium"
model_reasoning_summary = "concise"

# Policies
approval_policy = "unless-trusted"
sandbox_mode = "workspace-write"

# MCP servers
[mcp_servers.my-server]
command = "npx"
args = ["-y", "@my/mcp-server"]

# Model providers
[model_providers.custom]
base_url = "https://api.example.com"

# Profiles
[profiles.fast]
model = "gpt-4o-mini"

# Features
[features]
unified_exec = true
web_search_request = false

# TUI settings
[tui]
alternate_screen = "auto"
animations = true

# History
[history]
persistence = true
save_interval_sec = 30
```

### Config Schema

Auto-generated JSON Schema at `codex-rs/core/config.schema.json`

### Project Trust System

```toml
[projects."/path/to/project"]
trust_level = "trusted"  # or "untrusted"
```

Trust affects default approval policy and sandbox settings.

---

## Model Context Protocol (MCP)

### MCP Client Features

Codex can connect to MCP servers for extended tool capabilities:

```toml
[mcp_servers.filesystem]
command = "npx"
args = ["-y", "@modelcontextprotocol/server-filesystem", "/path"]

[mcp_servers.web]
transport = { type = "streamableHttp", url = "https://..." }
bearer_token_env_var = "MCP_TOKEN"
```

### MCP Server Mode

Codex itself can run as an MCP server:

```bash
codex mcp-server
```

This allows other agents to use Codex as a tool.

### MCP Tool Naming

MCP tools are namespaced: `mcp__<server>__<tool>`

### OAuth Support

Built-in OAuth flow for MCP servers requiring authentication:
- Keyring or file-based credential storage
- Automatic token refresh
- Browser-based login flow

### Connectors (Apps)

ChatGPT connectors integration for accessing external apps/services.

---

## Skills System

### Skill Definition

Skills are defined via `SKILL.md` files with YAML frontmatter:

```markdown
---
name: my-skill
description: What this skill does
metadata:
  short-description: Brief summary
---

# Skill Instructions

The actual prompt/instructions for the agent...
```

### Skill Discovery

Skills are loaded from multiple roots (precedence order):
1. **Repo** - `.codex/skills/` in project
2. **User** - `~/.codex/skills/`
3. **System** - Built-in skills
4. **Admin** - `/etc/codex/skills/`

### Skill Configuration

```toml
[skills."/path/to/SKILL.md"]
enabled = true
# Custom config per skill
```

### Skill Invocation

In TUI: `$skill-name` in message
In API: Include `skill` input item in turn

---

## Unique Features

### 1. Ghost Snapshots (Undo)

Automatic file state snapshots enabling undo functionality:

```toml
[ghost_snapshot]
ignore_large_untracked_files = 1048576  # 1MB
ignore_large_untracked_dirs = 100       # files
disable_warnings = false
```

### 2. Collaboration Modes

Experimental modes for different agent behaviors:
- Plan mode
- Execute mode
- Custom collaboration presets

### 3. Remote Compaction

Token-efficient history compaction via remote API calls.

### 4. Shell Snapshots

Capture and restore shell state across sessions.

### 5. Code Review System

Built-in code review with multiple targets:
- Uncommitted changes
- Base branch comparison
- Specific commits
- Custom review instructions

### 6. Session Persistence

Full conversation rollout to JSONL files:
- Resume any past session
- Fork from any point
- Archive old sessions

### 7. Feature Flags System

Comprehensive feature gating:

```rust
enum Feature {
    GhostCommit,          // Undo support
    ShellTool,            // Shell execution
    WebSearchRequest,     // Live web search
    WebSearchCached,      // Cached search
    UnifiedExec,          // Unified exec tool
    ShellSnapshot,        // Shell state capture
    ChildAgentsMd,        // Child agent instructions
    ApplyPatchFreeform,   // Freeform patch tool
    ExecPolicy,           // Starlark policies
    WindowsSandbox,       // Windows sandbox
    RemoteCompaction,     // Remote compaction
    Connectors,           // ChatGPT apps
    // ... more
}
```

### 8. Multi-Provider Support

Built-in support for multiple model providers:
- OpenAI
- Ollama (OSS)
- LMStudio (OSS)
- Custom providers

### 9. Terminal Auto-Detection

Automatic detection and adaptation for:
- Terminal type (Windows Terminal, iTerm, etc.)
- Color support
- Alternate screen capability
- WSL environment

### 10. Paste Burst Detection

Sophisticated paste detection for terminals without bracketed paste support.

---

## Key Code Patterns

### 1. Constrained Configuration

```rust
struct Constrained<T> {
    value: T,
    normalizer: Option<Box<dyn Fn(T) -> T>>,
}
```

Allows config values to be constrained by requirements.toml.

### 2. Event-Driven Architecture

```rust
// Producer
sess.send_event(&turn_context, EventMsg::...).await;

// Consumer
while let Some(event) = rx.recv().await {
    match event.msg {
        EventMsg::TurnCompleted(_) => break,
        // ...
    }
}
```

### 3. Config Layer Stack

Multi-layer config with precedence and source tracking.

### 4. Sandbox Manager Pattern

```rust
impl SandboxManager {
    fn select_initial(&self, policy, pref) -> SandboxType;
    fn transform(&self, spec, policy, ...) -> ExecEnv;
    fn denied(&self, sandbox, output) -> bool;
}
```

### 5. Tool Router Pattern

```rust
impl ToolRouter {
    fn route(&self, tool_call) -> Option<Handler>;
    fn execute(&self, handler, context) -> Result;
}
```

### 6. Truncation Policies

```rust
enum TruncationPolicy {
    None,
    MaxTokens(usize),
    MaxLines(usize),
    // ...
}
```

### 7. Protocol Serialization

All protocol types derive Serialize/Deserialize with serde.

---

## Recommendations for Porting to cortex-cli

### High-Value Features to Consider

1. **Sandbox System** - Multi-platform sandbox with policy control
2. **MCP Integration** - Both client and server modes
3. **Skills System** - Extensible skill framework
4. **Session Management** - Resume/fork/archive capabilities
5. **App Server Protocol** - IDE integration via JSON-RPC
6. **Feature Flags** - Staged rollout system
7. **Config Layer Stack** - Multi-source config merging
8. **Ghost Snapshots** - Undo functionality
9. **Code Review Mode** - Built-in review workflow
10. **Paste Burst Detection** - Windows terminal compatibility

### Architecture Patterns Worth Adopting

1. Event-driven agent communication
2. Constrained configuration with requirements enforcement
3. Tool router with handler abstraction
4. Protocol-first design with schema generation
5. Multi-layer configuration with source tracking

---

*Generated from Codex CLI codebase analysis*
*Source: C:\Users\Hi\Documents\orion_backup\orion_code\codex*
