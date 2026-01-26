# Codex Unique Modules Analysis

This document provides a detailed analysis of the unique/specialized modules in Codex (codex-rs).

---

## Table of Contents
1. [MCP Server (codex-rs/mcp-server/)](#1-mcp-server)
2. [App Server (codex-rs/app-server/)](#2-app-server)
3. [Apply Patch (codex-rs/apply-patch/)](#3-apply-patch)
4. [Execution Policy (codex-rs/execpolicy/)](#4-execution-policy)
5. [Ghost Snapshot/Undo System](#5-ghost-snapshotundo-system)
6. [Summary & Porting Assessment](#6-summary--porting-assessment)

---

## 1. MCP Server

**Location**: `codex-rs/mcp-server/`

### Key Functionality
The MCP (Model Context Protocol) server is a JSON-RPC based server implementing the standardized MCP protocol for AI model interaction.

### Architecture
```
lib.rs (entry point)
├── message_processor.rs    - Main request/response handler
├── codex_tool_config.rs    - Tool configuration & JSON schema
├── codex_tool_runner.rs    - Codex session execution
├── outgoing_message.rs     - Response message handling
├── exec_approval.rs        - Shell command approval
├── patch_approval.rs       - File patch approval
└── tool_handlers/          - Individual tool implementations
```

### Key APIs

#### Main Entry Point
```rust
pub async fn run_main(
    codex_linux_sandbox_exe: Option<PathBuf>,
    cli_config_overrides: CliConfigOverrides,
) -> IoResult<()>
```

#### Tool Definitions
- **`codex`** - Start a new Codex conversation session
- **`codex-reply`** - Continue an existing Codex conversation

#### Configuration Structure (CodexToolCallParam)
```rust
pub struct CodexToolCallParam {
    pub prompt: String,                           // Initial prompt
    pub model: Option<String>,                    // Model override
    pub profile: Option<String>,                  // Config profile
    pub cwd: Option<String>,                      // Working directory
    pub approval_policy: Option<ApprovalPolicy>,  // Command approval
    pub sandbox: Option<SandboxMode>,             // Sandbox mode
    pub config: Option<HashMap<String, Value>>,   // Config overrides
    pub base_instructions: Option<String>,        // Custom instructions
    pub developer_instructions: Option<String>,   // Developer messages
    pub compact_prompt: Option<String>,           // Compaction prompt
}
```

### Dependencies
- `mcp-types` - MCP protocol types
- `codex-core` - Core Codex functionality
- `codex-protocol` - Internal protocol types
- tokio (async runtime)
- serde_json (JSON handling)

### Complexity to Port: **MEDIUM-HIGH**
- Requires implementing MCP protocol types
- Heavy integration with codex-core
- Session management is complex
- Can be simplified if not using full MCP compliance

---

## 2. App Server

**Location**: `codex-rs/app-server/`

### Key Functionality
IDE integration server providing a JSON-RPC interface for IDE clients (VS Code extension, etc.).

### Architecture
```
lib.rs (entry point)
├── message_processor.rs           - Main message router
├── codex_message_processor.rs     - Codex-specific handlers (181K LoC!)
├── bespoke_event_handling.rs      - Custom event processing (92K LoC)
├── config_api.rs                  - Configuration management
├── fuzzy_file_search.rs           - File search functionality
├── models.rs                      - Supported models list
└── outgoing_message.rs            - Response handling
```

### Key APIs

#### Thread Management
- `thread/start` - Start a new conversation thread
- `thread/resume` - Resume an existing thread
- `thread/list` - List all threads
- `thread/archive` - Archive a thread
- `thread/fork` - Fork a thread at a specific point
- `thread/rollback` - Rollback to a previous state

#### Turn Management
- `turn/start` - Start a new turn
- `turn/interrupt` - Interrupt current turn

#### Authentication
- `auth/login` - Login with API key
- `auth/logout` - Logout
- `auth/status` - Get auth status
- `account/get` - Get account info
- `account/rateLimits` - Get rate limits

#### File Operations
- `fileChange/requestApproval` - Request file change approval
- `command/requestApproval` - Request command approval
- `fuzzyFileSearch` - Search files by pattern

#### MCP Server Management
- `mcp/serverStatus` - List MCP server status
- `mcp/oauthLogin` - Handle OAuth for MCP servers
- `mcp/refresh` - Refresh MCP server connections

### Key Notifications (Server → Client)
```rust
enum ServerNotification {
    ThreadStarted,
    TurnStarted,
    TurnCompleted,
    ItemStarted,
    ItemCompleted,
    AgentMessageDelta,
    ReasoningTextDelta,
    CommandExecutionOutputDelta,
    FileChangeOutputDelta,
    ErrorNotification,
    ThreadTokenUsageUpdated,
    // ... many more
}
```

### Dependencies
- `codex-app-server-protocol` - Protocol definitions
- `codex-core` - Core functionality
- `codex-feedback` - Telemetry
- `codex-login` - Authentication
- chrono (date/time)
- tokio (async)

### Complexity to Port: **VERY HIGH**
- Massive codebase (~181K lines in main processor)
- Deep integration with all Codex subsystems
- Complex event handling and state management
- Protocol compatibility considerations

---

## 3. Apply Patch

**Location**: `codex-rs/apply-patch/`

### Key Functionality
Custom patch format parser and applier for AI-generated code modifications. Uses a simpler format than standard unified diff.

### Patch Format
```
*** Begin Patch
*** Add File: path/to/new/file.txt
+line 1
+line 2

*** Delete File: path/to/delete.txt

*** Update File: path/to/existing.txt
*** Move to: path/to/new/location.txt  (optional)
@@ optional context line
 context line (unchanged)
-line to remove
+line to add
*** End of File  (optional marker)
*** End Patch
```

### Key Types

```rust
pub enum Hunk {
    AddFile { path: PathBuf, contents: String },
    DeleteFile { path: PathBuf },
    UpdateFile {
        path: PathBuf,
        move_path: Option<PathBuf>,
        chunks: Vec<UpdateFileChunk>,
    },
}

pub struct UpdateFileChunk {
    pub change_context: Option<String>,  // @@ marker content
    pub old_lines: Vec<String>,
    pub new_lines: Vec<String>,
    pub is_end_of_file: bool,
}

pub struct ApplyPatchAction {
    changes: HashMap<PathBuf, ApplyPatchFileChange>,
    pub patch: String,
    pub cwd: PathBuf,
}
```

### Key Functions

```rust
// Parse patch text into structured hunks
pub fn parse_patch(patch: &str) -> Result<ApplyPatchArgs, ParseError>;

// Apply patch and write changes to filesystem
pub fn apply_patch(
    patch: &str,
    stdout: &mut impl Write,
    stderr: &mut impl Write,
) -> Result<(), ApplyPatchError>;

// Generate unified diff from update chunks
pub fn unified_diff_from_chunks(
    path: &Path,
    chunks: &[UpdateFileChunk],
) -> Result<ApplyPatchFileUpdate, ApplyPatchError>;

// Parse from command invocation (handles heredoc wrapping)
pub fn maybe_parse_apply_patch_verified(argv: &[String]) -> MaybeApplyPatchVerified;
```

### Parser Features
- **Lenient mode**: Handles GPT-4.1's heredoc-wrapped patches
- **Unicode normalization**: Handles typographic dashes (en-dash, non-breaking hyphen)
- **Fuzzy matching**: `seek_sequence` for finding context in modified files

### Dependencies
- similar (diff library)
- thiserror (error handling)
- anyhow (error context)

### Complexity to Port: **MEDIUM**
- Self-contained parsing logic
- Well-defined format specification
- Main complexity is fuzzy matching
- ~35K lines including tests
- Can be ported as standalone module

---

## 4. Execution Policy

**Location**: `codex-rs/execpolicy/`

### Key Functionality
Policy engine for evaluating shell commands against allow/deny rules. Uses Starlark (Python-like DSL) for rule definitions.

### Architecture
```
lib.rs (exports)
├── policy.rs      - Policy evaluation engine
├── rule.rs        - Rule types and matching
├── parser.rs      - Starlark policy parser
├── decision.rs    - Allow/Deny/Prompt decisions
├── amend.rs       - Dynamic rule addition
└── error.rs       - Error types
```

### Key Types

```rust
pub enum Decision {
    Allow,
    Deny,
    Ask,  // Prompt user
}

pub enum RuleMatch {
    PrefixRuleMatch {
        matched_prefix: Vec<String>,
        decision: Decision,
        justification: Option<String>,
    },
    HeuristicsRuleMatch {
        command: Vec<String>,
        decision: Decision,
    },
}

pub struct Policy {
    rules_by_program: MultiMap<String, RuleRef>,
}

pub struct Evaluation {
    pub decision: Decision,
    pub matched_rules: Vec<RuleMatch>,
}
```

### Policy DSL (Starlark)

```python
# Allow git commands with specific subcommands
prefix_rule(
    pattern=["git", ["status", "log", "diff"]],
    decision="allow",
    match=["git status", "git log --oneline"],
    not_match=["git push --force"],
    justification="Safe git read operations"
)

# Deny dangerous commands
prefix_rule(
    pattern=["rm", "-rf", "/"],
    decision="deny"
)
```

### Key Functions

```rust
impl Policy {
    // Check single command
    pub fn check<F>(&self, cmd: &[String], heuristics_fallback: &F) -> Evaluation;
    
    // Check multiple commands
    pub fn check_multiple<Commands, F>(&self, commands: Commands, heuristics_fallback: &F) -> Evaluation;
    
    // Add rule dynamically
    pub fn add_prefix_rule(&mut self, prefix: &[String], decision: Decision) -> Result<()>;
}

impl PolicyParser {
    pub fn parse(&mut self, policy_identifier: &str, policy_file_contents: &str) -> Result<()>;
    pub fn build(self) -> Policy;
}
```

### Dependencies
- starlark (Starlark interpreter)
- multimap (multi-key map)
- shlex (shell parsing)

### Complexity to Port: **LOW-MEDIUM**
- Clean architecture with well-defined interfaces
- Starlark dependency is the main complexity
- Could simplify to JSON/TOML rules if Starlark not needed
- ~20K lines including tests

---

## 5. Ghost Snapshot/Undo System

**Location**: 
- `codex-rs/core/src/tasks/ghost_snapshot.rs` - Snapshot task
- `codex-rs/core/src/tasks/undo.rs` - Undo task  
- `codex-rs/utils/git/src/ghost_commits.rs` - Git operations

### Key Functionality
Creates git-based snapshots of the working directory before AI operations, enabling full undo capability.

### How It Works
1. Before each AI turn, create a "ghost commit" capturing current state
2. Ghost commits are detached (not on any branch)
3. Track untracked/ignored files separately
4. On undo, restore to previous ghost commit
5. Clean up new untracked files while preserving pre-existing ones

### Key Types

```rust
pub struct GhostCommit {
    id: String,
    parent: Option<String>,
    preexisting_untracked_files: Vec<PathBuf>,
    preexisting_untracked_dirs: Vec<PathBuf>,
}

pub struct GhostSnapshotConfig {
    pub ignore_large_untracked_files: Option<i64>,  // Skip files > threshold
    pub ignore_large_untracked_dirs: Option<i64>,   // Skip dirs with > N files
    pub disable_warnings: bool,
}

pub struct GhostSnapshotReport {
    pub large_untracked_dirs: Vec<LargeUntrackedDir>,
    pub ignored_untracked_files: Vec<IgnoredUntrackedFile>,
}
```

### Key Operations

```rust
// Create snapshot
pub fn create_ghost_commit(options: &CreateGhostCommitOptions) -> Result<GhostCommit>;
pub fn create_ghost_commit_with_report(options: &CreateGhostCommitOptions) 
    -> Result<(GhostCommit, GhostSnapshotReport)>;

// Restore snapshot
pub fn restore_ghost_commit(repo_path: &Path, commit: &GhostCommit) -> Result<()>;
pub fn restore_ghost_commit_with_options(
    options: &RestoreGhostCommitOptions,
    commit: &GhostCommit,
) -> Result<()>;
```

### Default Ignored Directories
```rust
const DEFAULT_IGNORED_DIR_NAMES: &[&str] = &[
    "node_modules", ".venv", "venv", "env", ".env",
    "dist", "build", ".pytest_cache", ".mypy_cache",
    ".cache", ".tox", "__pycache__",
];
```

### Git Plumbing Commands Used
```bash
# Create ghost commit (using temporary index)
GIT_INDEX_FILE=/tmp/index git read-tree HEAD
GIT_INDEX_FILE=/tmp/index git add --all -- <paths>
GIT_INDEX_FILE=/tmp/index git write-tree
GIT_INDEX_FILE=/tmp/index git commit-tree <tree> -p <parent> -m "codex snapshot"

# Restore
git restore --source <commit> --worktree -- <prefix>
```

### Dependencies
- git command-line (spawns git processes)
- tempfile (temporary directories)
- walkdir (directory traversal)

### Complexity to Port: **MEDIUM**
- Requires git repository integration
- Complex handling of untracked/ignored files
- Subdirectory-aware operations
- ~1800 lines including tests
- Could be simplified if full subdirectory support not needed

---

## 6. Summary & Porting Assessment

### Module Comparison

| Module | Lines of Code | External Dependencies | Complexity | Priority |
|--------|---------------|----------------------|------------|----------|
| MCP Server | ~15K | mcp-types, tokio | Medium-High | Medium |
| App Server | ~300K | Many | Very High | Low |
| Apply Patch | ~35K | similar | Medium | High |
| Exec Policy | ~20K | starlark | Low-Medium | Medium |
| Ghost/Undo | ~3K | git CLI | Medium | High |

### Recommended Porting Order

1. **Apply Patch** - Self-contained, essential for AI code editing
2. **Ghost/Undo** - Essential for safe AI operations, git-based
3. **Exec Policy** - Security-critical, could simplify DSL
4. **MCP Server** - Only if MCP protocol support needed
5. **App Server** - Consider building from scratch with simplified API

### Key Architectural Decisions for Porting

1. **Protocol Format**
   - Consider simplifying app-server protocol (it's massive)
   - MCP protocol is standardized but complex
   - Could use simpler REST/WebSocket API

2. **Policy Engine**
   - Starlark adds complexity
   - Could use JSON/TOML/YAML rules instead
   - Consider embedding a simpler rule engine

3. **Git Integration**
   - Ghost commits require git plumbing
   - Could use libgit2 binding instead of CLI
   - Consider optional git integration

4. **Patch Format**
   - Custom format is simpler than unified diff
   - Worth keeping for AI compatibility
   - Parser is well-documented

### Not Found Modules

The following modules mentioned in the task were **not present** in codex-rs:
- `ghost/` - Integrated into `core/src/tasks/` and `utils/git/`
- `suggest/` - Not found as separate module
- `review/` - Integrated into `core/` 
- `notify-debouncer/` - Uses `notify` crate directly, no wrapper

### Integration Points

All modules integrate through `codex-core` which provides:
- Config management
- Thread/session management  
- Auth management
- Event system
- Tool execution
- MCP connection management
