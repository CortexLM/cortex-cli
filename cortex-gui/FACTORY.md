# Agent Factory Mode

## Vision

Agent Factory is a visual node-based interface integrated into Orion Desktop that enables users to create, orchestrate, and supervise AI agents. Similar to Scratch or n8n, it provides a no-code/low-code approach to building intelligent agent workflows with complete control over their behavior.

---

## Table of Contents

1. [Architecture Overview](#1-architecture-overview)
2. [Node Types](#2-node-types)
3. [Interception System](#3-interception-system)
4. [Multi-Agent Orchestration](#4-multi-agent-orchestration)
5. [UI Panels](#5-ui-panels)
6. [Data Structures](#6-data-structures)
7. [Tauri Backend Commands](#7-tauri-backend-commands)
8. [File Structure](#8-file-structure)
9. [Persistence](#9-persistence)
10. [Integration with Cortex Core](#10-integration-with-cortex-core)

---

## 1. Architecture Overview

```
┌─────────────────────────────────────────────────────────────────────────┐
│                         ORION DESKTOP                                   │
├─────────────────────────────────────────────────────────────────────────┤
│                                                                         │
│  ┌─────────────────────────────────────────────────────────────────┐   │
│  │                    AGENT FACTORY MODE                            │   │
│  ├─────────────────────────────────────────────────────────────────┤   │
│  │                                                                  │   │
│  │  ┌────────────┐ ┌──────────────────────────┐ ┌───────────────┐  │   │
│  │  │   NODE     │ │                          │ │   INSPECTOR   │  │   │
│  │  │  PALETTE   │ │       CANVAS             │ │    PANEL      │  │   │
│  │  │            │ │   (Visual Workflow)      │ │               │  │   │
│  │  │ • Agents   │ │                          │ │ • Node Config │  │   │
│  │  │ • Triggers │ │   [Node]──▶[Node]──▶     │ │ • Properties  │  │   │
│  │  │ • Actions  │ │      │         │         │ │ • Validation  │  │   │
│  │  │ • Logic    │ │      ▼         ▼         │ │               │  │   │
│  │  │ • Utils    │ │   [Node]   [Node]        │ │               │  │   │
│  │  │            │ │                          │ │               │  │   │
│  │  └────────────┘ └──────────────────────────┘ └───────────────┘  │   │
│  │                                                                  │   │
│  │  ┌───────────────────────────────────────────────────────────┐  │   │
│  │  │                   BOTTOM PANELS (Tabs)                     │  │   │
│  │  ├───────────────────────────────────────────────────────────┤  │   │
│  │  │ [Console] [Live Monitor] [Audit Log] [Approvals]          │  │   │
│  │  └───────────────────────────────────────────────────────────┘  │   │
│  │                                                                  │   │
│  └─────────────────────────────────────────────────────────────────┘   │
│                                                                         │
├─────────────────────────────────────────────────────────────────────────┤
│                    TAURI BACKEND (Rust)                                 │
│  ┌──────────────┐ ┌──────────────┐ ┌──────────────┐ ┌──────────────┐  │
│  │   Workflow   │ │    Agent     │ │ Interception │ │    Audit     │  │
│  │   Executor   │ │ Orchestrator │ │    Engine    │ │   Logger     │  │
│  └──────────────┘ └──────────────┘ └──────────────┘ └──────────────┘  │
├─────────────────────────────────────────────────────────────────────────┤
│                    CORTEX CORE INTEGRATION                              │
│  ┌──────────────┐ ┌──────────────┐ ┌──────────────┐ ┌──────────────┐  │
│  │    Agents    │ │    Hooks     │ │    Tools     │ │   Sessions   │  │
│  │   Registry   │ │   System     │ │   Registry   │ │   Manager    │  │
│  └──────────────┘ └──────────────┘ └──────────────┘ └──────────────┘  │
└─────────────────────────────────────────────────────────────────────────┘
```

---

## 2. Node Types

### 2.1 Agent Node (🤖)
Represents a configurable AI agent.

```
┌─────────────────────────────┐
│ 🤖 CodeReviewer             │
├─────────────────────────────┤
│ ● input                     │
│                             │
│ Model: claude-sonnet        │
│ Temperature: 0.3            │
│ Tools: read, grep           │
│ Max Steps: 10               │
│                             │
│               output ●      │
│               error  ●      │
└─────────────────────────────┘
```

**Configuration:**
- Name and description
- Model (provider + model ID)
- Temperature, top_p, max tokens
- Enabled/disabled tools
- Permissions (edit, bash, webfetch)
- Custom system prompt
- Input/output schema
- Max steps limit

### 2.2 Trigger Node (⚡)
Initiates workflow execution on events.

```
┌─────────────────────────────┐
│ ⚡ On File Edited           │
├─────────────────────────────┤
│                             │
│ Pattern: **/*.ts            │
│ Exclude: node_modules       │
│ Debounce: 500ms             │
│                             │
│               event ●       │
└─────────────────────────────┘
```

**Trigger Types:**
- `file_created` - File created
- `file_edited` - File modified
- `file_deleted` - File deleted
- `schedule` - Cron/interval
- `git_commit` - After commit
- `git_push` - After push
- `manual` - Manual trigger
- `webhook` - HTTP webhook
- `agent_complete` - Another agent completes
- `on_error` - On error event

### 2.3 Action Node (▶)
Executes concrete actions.

```
┌─────────────────────────────┐
│ ▶ Run Command               │
├─────────────────────────────┤
│ ● input                     │
│                             │
│ Command: npm run lint       │
│ Timeout: 30s                │
│ CWD: {{project.root}}       │
│                             │
│               stdout ●      │
│               stderr ●      │
│               code   ●      │
└─────────────────────────────┘
```

**Action Types:**
- `run_command` - Execute bash command
- `read_file` - Read file content
- `write_file` - Write to file
- `http_request` - HTTP/API call
- `send_notification` - Toast/system notification
- `git_operation` - Commit, push, branch
- `transform_data` - Transform data (JSON, regex)
- `delay` - Wait N seconds
- `log` - Log message

### 2.4 Logic Node (◇)
Controls execution flow.

```
┌─────────────────────────────┐
│ ◇ Condition                 │
├─────────────────────────────┤
│ ● input                     │
│                             │
│ If: {{data.errors}} > 0     │
│                             │
│               true  ●       │
│               false ●       │
└─────────────────────────────┘
```

**Logic Types:**
- `condition` - If/else branching
- `switch` - Multiple branches
- `loop` - For each / while
- `parallel` - Parallel execution
- `merge` - Merge branches
- `wait_all` - Wait for multiple inputs
- `gate` - Block until condition

### 2.5 Supervisor Node (🔭)
Special supervision node.

```
┌─────────────────────────────┐
│ 🔭 SUPERVISOR               │
├─────────────────────────────┤
│                             │
│ Watching: [Agent A, B, C]   │
│                             │
│ Intercept:                  │
│  ☑ Tool calls               │
│  ☑ File writes              │
│  ☑ Bash commands            │
│  ☐ All outputs              │
│                             │
│ On Violation: [Pause ▼]     │
│                             │
│            decisions ●      │
│            alerts    ●      │
└─────────────────────────────┘
```

### 2.6 Message Node (💬)
Inter-agent communication.

```
┌─────────────────────────────┐
│ 💬 Agent Message            │
├─────────────────────────────┤
│ ● trigger                   │
│                             │
│ From: {{source.agent}}      │
│ To: [Agent B ▼]             │
│ Message: {{data.summary}}   │
│                             │
│              response ●     │
└─────────────────────────────┘
```

---

## 3. Interception System

### 3.1 Opt-in Configuration

```yaml
interception:
  enabled: true
  mode: hybrid  # 'rules' | 'supervisor' | 'hybrid'
  
  intercept:
    tool_calls: true
    file_writes: true
    bash_commands: true
    network_requests: false
    agent_outputs: false
  
  rules:
    - pattern: "rm -rf"
      action: deny
      message: "Destructive command blocked"
    - pattern: "DROP TABLE"
      action: deny
  
  supervisor:
    agent: "Supervisor"
    timeout_secs: 10
    fallback: deny
```

### 3.2 Interception Pipeline

```
┌─────────────────────────────────────────────────────────────────────┐
│                    INTERCEPTION PIPELINE                            │
├─────────────────────────────────────────────────────────────────────┤
│                                                                     │
│  Agent Request                                                      │
│       │                                                             │
│       ▼                                                             │
│  ┌─────────────────┐                                               │
│  │ 1. FAST RULES   │ ─── Match pattern? ──▶ DENY/ALLOW (instant)  │
│  └────────┬────────┘                                               │
│           │ no match                                                │
│           ▼                                                         │
│  ┌─────────────────┐                                               │
│  │ 2. RISK SCORING │ ─── Low risk? ──▶ ALLOW (fast path)          │
│  └────────┬────────┘                                               │
│           │ medium/high risk                                        │
│           ▼                                                         │
│  ┌─────────────────┐                                               │
│  │ 3. SUPERVISOR   │ ─── AI Analysis ──▶ Decision                  │
│  │    AGENT        │                                               │
│  └────────┬────────┘                                               │
│           │                                                         │
│           ▼                                                         │
│  ┌─────────────────────────────────────────────────────────────┐   │
│  │                      DECISION                                │   │
│  │  • ALLOW    ──▶ Execute as-is                               │   │
│  │  • MODIFY   ──▶ Execute modified version                    │   │
│  │  • DENY     ──▶ Block, notify agent                         │   │
│  │  • PAUSE    ──▶ Wait for human approval                     │   │
│  │  • STOP     ──▶ Terminate agent entirely                    │   │
│  │  • DELEGATE ──▶ Pass to another agent                       │   │
│  └─────────────────────────────────────────────────────────────┘   │
│                                                                     │
└─────────────────────────────────────────────────────────────────────┘
```

### 3.3 Supervisor Decision Schema

```rust
pub struct SupervisorDecision {
    pub action: DecisionAction,
    pub reason: String,
    pub confidence: f32,
    pub continue_execution: bool,
    pub modification: Option<Modification>,
    pub requires_human_approval: bool,
    pub approval_message: Option<String>,
    pub delegate_to: Option<String>,
    pub delegate_input: Option<serde_json::Value>,
    pub feedback_to_agent: Option<String>,
    pub risk_level: RiskLevel,
    pub tags: Vec<String>,
}

pub enum DecisionAction {
    Allow,
    Deny,
    Modify,
    Pause,
    Stop,
    Delegate,
}

pub enum RiskLevel {
    Low,
    Medium,
    High,
    Critical,
}
```

---

## 4. Multi-Agent Orchestration

### 4.1 Orchestration Patterns

**Pipeline (Sequential)**
```
Input ──▶ Agent A ──▶ Agent B ──▶ Agent C ──▶ Output
```

**Parallel Fan-out/Fan-in**
```
              ┌──▶ Agent A ──┐
Input ──▶ Split ──▶ Agent B ──▶ Merge ──▶ Output
              └──▶ Agent C ──┘
```

**Hierarchical Supervisor**
```
                   Supervisor
                   /    |    \
                  /     |     \
            Agent A  Agent B  Agent C
```

**Agent Communication**
```
Agent A ◀────Message────▶ Agent B
   │                          │
   └────────Shared State──────┘
```

**Dynamic Swarm**
```
Coordinator ───▶ Spawn Agent 1 (task 1)
    │
    ├──────────▶ Spawn Agent 2 (task 2)
    │
    └──────────▶ Spawn Agent N (task N)
```

**Debate Pattern**
```
Agent Pro ◀──Argument──▶ Agent Con
              │
              ▼
         Judge Agent
              │
              ▼
        Final Decision
```

---

## 5. UI Panels

### 5.1 Console Panel
Real-time execution logs.

```
┌─────────────────────────────────────────────────────────────────────┐
│ CONSOLE                                          [All ▼] [Clear]    │
├─────────────────────────────────────────────────────────────────────┤
│ 12:34:01.123 [INFO]  Workflow "Code Review" started                │
│ 12:34:01.456 [DEBUG] Trigger fired: FileEdited (src/app.ts)        │
│ 12:34:01.789 [INFO]  Agent "Analyzer" starting...                  │
│ 12:34:02.000 [TOOL]  Analyzer → read_file (src/app.ts)             │
│ 12:34:05.000 [INFO]  Analyzer completed (3.2s, 5 tool calls)       │
│ 12:34:05.500 [INTERCEPT] Fixer wants: write_file (src/app.ts)      │
│ 12:34:06.200 [DECISION] ALLOW (confidence: 0.95)                   │
│ 12:34:08.000 [OK]    Workflow completed (6.9s)                     │
└─────────────────────────────────────────────────────────────────────┘
```

### 5.2 Live Monitor Panel
Real-time agent state.

```
┌─────────────────────────────────────────────────────────────────────┐
│ LIVE MONITOR                                              [Pause]   │
├─────────────────────────────────────────────────────────────────────┤
│ ┌─────────────────────────────────────────────────────────────────┐│
│ │ 🤖 Analyzer                                    [Running] 3.2s   ││
│ │ ├─ Step 1/10 ████████░░░░░░░░░░░░                              ││
│ │ ├─ Current: Calling tool "grep"                                 ││
│ │ ├─ Tokens: 1,234 / 4,096                                       ││
│ │ └─ Tools: read(2) grep(1)                                      ││
│ └─────────────────────────────────────────────────────────────────┘│
│ ┌─────────────────────────────────────────────────────────────────┐│
│ │ 🔭 Supervisor                                  [Watching]       ││
│ │ ├─ Monitoring: Analyzer, Fixer                                 ││
│ │ ├─ Decisions: 3 allow, 0 deny                                  ││
│ │ └─ Alerts: 0                                                   ││
│ └─────────────────────────────────────────────────────────────────┘│
└─────────────────────────────────────────────────────────────────────┘
```

### 5.3 Audit Log Panel
Complete decision history.

```
┌─────────────────────────────────────────────────────────────────────┐
│ AUDIT LOG                                    [Export] [Filter ▼]    │
├─────────────────────────────────────────────────────────────────────┤
│ ┌─────┬──────────┬─────────┬──────────┬────────┬─────────────────┐ │
│ │ ID  │ Time     │ Agent   │ Action   │Decision│ Reason          │ │
│ ├─────┼──────────┼─────────┼──────────┼────────┼─────────────────┤ │
│ │ 127 │ 12:34:06 │ Fixer   │write_file│ ALLOW  │ Safe edit       │ │
│ │ 126 │ 12:34:05 │ Fixer   │ bash     │ DENY   │ rm -rf blocked  │ │
│ │ 125 │ 12:34:04 │ Analyzer│ grep     │ ALLOW  │ Read-only       │ │
│ └─────┴──────────┴─────────┴──────────┴────────┴─────────────────┘ │
└─────────────────────────────────────────────────────────────────────┘
```

### 5.4 Approvals Panel
Pending human approvals queue.

```
┌─────────────────────────────────────────────────────────────────────┐
│ APPROVALS                                              [2 pending]  │
├─────────────────────────────────────────────────────────────────────┤
│ ┌─────────────────────────────────────────────────────────────────┐│
│ │ ⏸️ PENDING APPROVAL                                   #128      ││
│ │                                                                  ││
│ │ Agent: Fixer                                                    ││
│ │ Action: write_file                                              ││
│ │ File: src/database/migrations/001_drop_users.sql                ││
│ │                                                                  ││
│ │ Supervisor says:                                                ││
│ │ "This migration will DROP the users table. Destructive."        ││
│ │                                                                  ││
│ │ Risk Level: 🔴 CRITICAL                                         ││
│ │                                                                  ││
│ │        [✓ Approve]  [✗ Deny]  [✎ Modify]  [⏭ Skip]             ││
│ └─────────────────────────────────────────────────────────────────┘│
└─────────────────────────────────────────────────────────────────────┘
```

---

## 6. Data Structures

### 6.1 Workflow Definition

```typescript
interface Workflow {
  id: string;
  name: string;
  version: number;
  description: string;
  
  // Nodes and edges
  nodes: WorkflowNode[];
  edges: WorkflowEdge[];
  
  // Global configuration
  variables: Record<string, any>;
  settings: WorkflowSettings;
  
  // Interception config (opt-in)
  interception?: InterceptionConfig;
  
  // Metadata
  created_at: string;
  updated_at: string;
  author: string;
  tags: string[];
}

interface WorkflowNode {
  id: string;
  type: NodeType;
  position: { x: number; y: number };
  data: NodeData;
  inputs: Port[];
  outputs: Port[];
}

type NodeType = 
  | 'trigger'
  | 'agent'
  | 'action'
  | 'condition'
  | 'switch'
  | 'loop'
  | 'parallel'
  | 'merge'
  | 'transform'
  | 'supervisor'
  | 'message'
  | 'subworkflow';

interface WorkflowEdge {
  id: string;
  source: string;
  source_port: string;
  target: string;
  target_port: string;
  condition?: string;
}
```

### 6.2 Agent Runtime State

```typescript
interface AgentRuntimeState {
  id: string;
  agent_name: string;
  status: AgentStatus;
  
  // Execution tracking
  current_step: number;
  total_steps: number;
  steps: StepExecution[];
  
  // Real-time data
  current_tool?: string;
  current_input?: any;
  pending_output?: any;
  
  // Metrics
  started_at: string;
  duration_ms: number;
  tokens_used: number;
  tool_calls: number;
  
  // Supervision
  supervisor_notes: SupervisorNote[];
  interventions: Intervention[];
}

type AgentStatus = 
  | 'initializing'
  | 'running'
  | 'waiting_approval'
  | 'paused'
  | 'completed'
  | 'failed'
  | 'cancelled'
  | 'timed_out';
```

### 6.3 Audit Entry

```typescript
interface AuditEntry {
  id: string;
  timestamp: string;
  workflow_id: string;
  workflow_name: string;
  
  // Context
  agent_id: string;
  agent_name: string;
  step_number: number;
  
  // Action details
  action_type: string;
  action_input: any;
  
  // Decision
  decision: DecisionAction;
  decision_reason: string;
  decision_confidence: number;
  decided_by: 'rules' | 'supervisor' | 'human';
  
  // Risk assessment
  risk_level: RiskLevel;
  tags: string[];
  
  // Outcome
  was_executed: boolean;
  execution_result?: any;
  error?: string;
}
```

---

## 7. Tauri Backend Commands

### 7.1 Workflow Commands

```rust
#[tauri::command]
async fn factory_create_workflow(workflow: WorkflowDefinition) -> Result<String, String>;

#[tauri::command]
async fn factory_update_workflow(id: String, workflow: WorkflowDefinition) -> Result<(), String>;

#[tauri::command]
async fn factory_delete_workflow(id: String) -> Result<(), String>;

#[tauri::command]
async fn factory_list_workflows() -> Result<Vec<WorkflowSummary>, String>;

#[tauri::command]
async fn factory_get_workflow(id: String) -> Result<WorkflowDefinition, String>;

#[tauri::command]
async fn factory_export_workflow(id: String) -> Result<String, String>;

#[tauri::command]
async fn factory_import_workflow(yaml_content: String) -> Result<String, String>;
```

### 7.2 Execution Commands

```rust
#[tauri::command]
async fn factory_start_workflow(
    id: String,
    initial_data: Option<serde_json::Value>,
    app_handle: tauri::AppHandle
) -> Result<String, String>;  // Returns execution_id

#[tauri::command]
async fn factory_stop_workflow(execution_id: String) -> Result<(), String>;

#[tauri::command]
async fn factory_pause_workflow(execution_id: String) -> Result<(), String>;

#[tauri::command]
async fn factory_resume_workflow(execution_id: String) -> Result<(), String>;

#[tauri::command]
async fn factory_get_execution_state(execution_id: String) -> Result<ExecutionState, String>;
```

### 7.3 Agent Commands

```rust
#[tauri::command]
async fn factory_list_agents() -> Result<Vec<AgentInfo>, String>;

#[tauri::command]
async fn factory_create_agent(agent: AgentDefinition) -> Result<String, String>;

#[tauri::command]
async fn factory_update_agent(name: String, agent: AgentDefinition) -> Result<(), String>;

#[tauri::command]
async fn factory_delete_agent(name: String) -> Result<(), String>;

#[tauri::command]
async fn factory_get_agent_state(execution_id: String, agent_id: String) -> Result<AgentRuntimeState, String>;
```

### 7.4 Approval Commands

```rust
#[tauri::command]
async fn factory_list_pending_approvals() -> Result<Vec<PendingApproval>, String>;

#[tauri::command]
async fn factory_approve_action(approval_id: String) -> Result<(), String>;

#[tauri::command]
async fn factory_deny_action(approval_id: String, reason: String) -> Result<(), String>;

#[tauri::command]
async fn factory_modify_action(
    approval_id: String,
    modification: Modification
) -> Result<(), String>;
```

### 7.5 Audit Commands

```rust
#[tauri::command]
async fn factory_get_audit_log(
    filter: AuditFilter,
    pagination: Pagination
) -> Result<AuditLogPage, String>;

#[tauri::command]
async fn factory_export_audit_log(
    filter: AuditFilter,
    format: ExportFormat
) -> Result<String, String>;

#[tauri::command]
async fn factory_get_audit_entry(id: String) -> Result<AuditEntry, String>;
```

### 7.6 Event Subscriptions

```rust
// Events emitted to frontend
pub enum FactoryEvent {
    // Workflow events
    WorkflowStarted { execution_id: String, workflow_id: String },
    WorkflowCompleted { execution_id: String, result: serde_json::Value },
    WorkflowFailed { execution_id: String, error: String },
    
    // Agent events
    AgentStarted { execution_id: String, agent_id: String },
    AgentStepStarted { execution_id: String, agent_id: String, step: u32 },
    AgentToolCall { execution_id: String, agent_id: String, tool: String, input: serde_json::Value },
    AgentStepCompleted { execution_id: String, agent_id: String, step: u32 },
    AgentCompleted { execution_id: String, agent_id: String, output: serde_json::Value },
    AgentFailed { execution_id: String, agent_id: String, error: String },
    
    // Interception events
    InterceptionTriggered { execution_id: String, request: InterceptionRequest },
    DecisionMade { execution_id: String, decision: SupervisorDecision },
    ApprovalRequired { execution_id: String, approval: PendingApproval },
    
    // Audit events
    AuditEntryCreated { entry: AuditEntry },
    
    // Console logs
    ConsoleLog { execution_id: String, level: LogLevel, message: String, timestamp: String },
}
```

---

## 8. File Structure

### 8.1 Frontend (TypeScript/SolidJS)

```
desktop/src/
├── components/
│   └── factory/
│       ├── AgentFactory.tsx              # Main container
│       │
│       ├── canvas/
│       │   ├── FactoryCanvas.tsx         # Node-based canvas
│       │   ├── CanvasToolbar.tsx         # Zoom, fit, controls
│       │   ├── CanvasBackground.tsx      # Grid background
│       │   ├── MiniMap.tsx               # Overview minimap
│       │   ├── ConnectionLine.tsx        # Edge rendering
│       │   └── SelectionBox.tsx          # Multi-selection
│       │
│       ├── nodes/
│       │   ├── BaseNode.tsx              # Base node component
│       │   ├── NodePort.tsx              # Input/output ports
│       │   ├── AgentNode.tsx             # Agent node
│       │   ├── TriggerNode.tsx           # Trigger node
│       │   ├── ActionNode.tsx            # Action node
│       │   ├── LogicNode.tsx             # Condition/switch/loop
│       │   ├── SupervisorNode.tsx        # Supervisor node
│       │   ├── MessageNode.tsx           # Communication node
│       │   └── index.ts                  # Node registry
│       │
│       ├── panels/
│       │   ├── NodePalette.tsx           # Draggable node library
│       │   ├── Inspector.tsx             # Node configuration
│       │   ├── ConsolePanel.tsx          # Execution logs
│       │   ├── LiveMonitor.tsx           # Real-time agent state
│       │   ├── AuditLog.tsx              # Decision history
│       │   └── ApprovalsPanel.tsx        # Pending approvals
│       │
│       ├── builders/
│       │   ├── AgentBuilder.tsx          # Create/edit agents
│       │   ├── WorkflowSettings.tsx      # Workflow configuration
│       │   ├── RulesEditor.tsx           # Interception rules
│       │   └── PromptEditor.tsx          # System prompt editor
│       │
│       ├── dialogs/
│       │   ├── TemplateGallery.tsx       # Pre-built templates
│       │   ├── ImportExportDialog.tsx    # Import/export
│       │   ├── VersionHistory.tsx        # Version history
│       │   └── ApprovalDialog.tsx        # Approval modal
│       │
│       └── index.ts                      # Public exports
│
├── services/
│   └── factory/
│       ├── factoryService.ts             # Tauri command bindings
│       ├── eventService.ts               # Event subscriptions
│       └── types.ts                      # TypeScript types
│
├── context/
│   └── FactoryContext.tsx                # Factory state context
│
└── hooks/
    └── factory/
        ├── useWorkflow.ts                # Workflow management
        ├── useExecution.ts               # Execution state
        ├── useAudit.ts                   # Audit log access
        └── useApprovals.ts               # Approvals management
```

### 8.2 Backend (Rust/Tauri)

```
src-tauri/src/
├── factory/
│   ├── mod.rs                            # Module exports
│   ├── commands.rs                       # Tauri commands
│   ├── workflow.rs                       # Workflow types
│   ├── executor.rs                       # Workflow executor
│   ├── orchestrator.rs                   # Agent orchestration
│   ├── interception.rs                   # Interception engine
│   ├── supervisor.rs                     # Supervisor logic
│   ├── audit.rs                          # Audit logging
│   ├── persistence.rs                    # Save/load workflows
│   ├── events.rs                         # Event emission
│   └── types.rs                          # Shared types
```

### 8.3 Cortex Core Integration

```
cli/cortex-core/src/
├── factory/
│   ├── mod.rs                            # Module exports
│   ├── workflow_runtime.rs               # Core workflow runtime
│   ├── agent_pool.rs                     # Agent pool management
│   ├── interception_engine.rs            # Core interception logic
│   ├── rule_engine.rs                    # Fast rules evaluation
│   └── types.rs                          # Shared types
```

---

## 9. Persistence

### 9.1 File Structure

```
.cortex/
└── factory/
    ├── config.yaml                       # Global configuration
    ├── workflows/
    │   ├── code-review.yaml              # Workflow definition
    │   ├── code-review.meta.json         # Metadata (versions)
    │   ├── security-scan.yaml
    │   └── auto-docs.yaml
    ├── agents/
    │   ├── code-reviewer.yaml            # Custom agent
    │   ├── security-auditor.yaml
    │   └── supervisor.yaml
    ├── rules/
    │   ├── safety-rules.yaml             # Safety rules
    │   └── project-rules.yaml            # Project-specific rules
    ├── templates/
    │   └── ...                           # Imported templates
    └── audit/
        ├── 2025-01-05.jsonl              # Daily audit logs
        └── audit.db                      # SQLite for querying
```

### 9.2 Workflow YAML Format

```yaml
name: "Auto Code Review"
version: 2
description: "Automatically review code on file save"
author: "user@example.com"
tags: ["code-quality", "automation"]

variables:
  max_file_size: 100000
  supported_extensions: [".ts", ".tsx", ".js", ".jsx"]

interception:
  enabled: true
  mode: hybrid
  intercept:
    file_writes: true
    bash_commands: true
  rules:
    - pattern: "rm -rf"
      action: deny
  supervisor:
    agent: "Supervisor"
    timeout_secs: 10

nodes:
  - id: trigger_1
    type: trigger
    subtype: file_edited
    position: { x: 100, y: 100 }
    config:
      pattern: "**/*.{ts,tsx}"
      exclude: ["node_modules/**", "dist/**"]

  - id: agent_analyzer
    type: agent
    position: { x: 300, y: 100 }
    config:
      agent: "CodeAnalyzer"
      input_mapping:
        file_path: "{{trigger_1.event.path}}"
        content: "{{trigger_1.event.content}}"

edges:
  - from: trigger_1
    from_port: event
    to: agent_analyzer
    to_port: input
```

---

## 10. Integration with Cortex Core

### 10.1 Agent Registry Integration

The Factory will leverage the existing `cortex-agents` crate:

```rust
use cortex_agents::{AgentRegistry, AgentInfo, AgentMode};

impl FactoryOrchestrator {
    pub async fn get_available_agents(&self) -> Vec<AgentInfo> {
        self.agent_registry.list_agents().await
    }
    
    pub async fn spawn_agent(&self, name: &str, input: Value) -> Result<AgentHandle> {
        let agent = self.agent_registry.get_agent(name)?;
        // Create agent session with factory context
        // ...
    }
}
```

### 10.2 Hook System Integration

The Factory extends the existing hook system:

```rust
use cortex_core::hooks::{HookRegistry, HookEvent, HookHandler};

// Factory-specific hooks
pub enum FactoryHookEvent {
    PreNodeExecution,
    PostNodeExecution,
    PreAgentSpawn,
    PostAgentComplete,
    OnInterception,
    OnDecision,
}

// Register factory hooks with core system
pub fn register_factory_hooks(hook_registry: &HookRegistry) {
    hook_registry.register(Arc::new(FactoryInterceptionHook::new()));
    hook_registry.register(Arc::new(FactoryAuditHook::new()));
}
```

### 10.3 Tool Registry Integration

The Factory uses the existing tool system:

```rust
use cortex_core::tools::{ToolRegistry, ToolHandler};

impl FactoryExecutor {
    pub async fn execute_tool(
        &self,
        agent_id: &str,
        tool: &str,
        input: Value
    ) -> Result<Value> {
        // Check interception rules first
        let decision = self.interception_engine
            .check_tool_call(agent_id, tool, &input)
            .await?;
        
        match decision.action {
            DecisionAction::Allow => {
                self.tool_registry.execute(tool, input).await
            }
            DecisionAction::Modify => {
                let modified_input = decision.modification.unwrap();
                self.tool_registry.execute(tool, modified_input).await
            }
            DecisionAction::Deny => {
                Err(FactoryError::ActionDenied(decision.reason))
            }
            DecisionAction::Pause => {
                self.request_human_approval(agent_id, tool, input).await
            }
            // ...
        }
    }
}
```

---

## Summary

Agent Factory provides:

| Feature | Description |
|---------|-------------|
| **Visual Canvas** | Drag & drop nodes, visual connections |
| **Multi-Agent** | Orchestrate multiple agents in parallel or sequence |
| **Inter-Agent Communication** | Agents can send messages to each other |
| **Supervisor Agent** | AI agent that monitors others in real-time |
| **Interception (Opt-in)** | Intercept actions before execution |
| **Structured Decisions** | Allow/Deny/Modify/Pause/Stop |
| **Human-in-the-Loop** | Pause for human approval |
| **Automatic Rules** | Fast rules without AI |
| **Live Monitor** | See each agent step-by-step |
| **Complete Audit** | Log all decisions |
| **Local Persistence** | Store in `.cortex/factory/` |
| **Workflow Sharing** | Export/import YAML |
| **Templates** | Pre-built workflows |
| **Orion UI Integration** | Uses existing components |
| **Tauri Backend** | Rust-powered execution |
| **Cortex Core Integration** | Leverages existing agent/hook/tool systems |
