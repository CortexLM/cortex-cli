# Agent Factory

The Agent Factory is a visual, node-based workflow builder for designing, configuring, and monitoring AI agent workflows in Orion. It provides an intuitive drag-and-drop interface similar to n8n or React Flow.

## Overview

Agent Factory enables users to:
- Design complex multi-agent workflows visually
- Configure AI agents with custom prompts and tools
- Monitor workflow execution in real-time
- Manage approval gates for sensitive operations
- View comprehensive audit logs

## Getting Started

### Basic Usage

```tsx
import { AgentFactory } from '@/components/factory';

function MyWorkflowPage() {
  return (
    <AgentFactory
      workflowId="my-workflow-id"
      onWorkflowChange={(id) => console.log('Workflow changed:', id)}
    />
  );
}
```

### With Hooks

```tsx
import { useWorkflow, useExecution } from '@/hooks/factory';

function WorkflowStatus({ workflowId }) {
  const workflow = useWorkflow(() => workflowId);
  const execution = useExecution(() => workflow.executionId);

  return (
    <div>
      <p>Status: {execution.status()}</p>
      <p>Progress: {execution.progress()}%</p>
    </div>
  );
}
```

## Component Structure

```
factory/
├── AgentFactory.tsx       # Main container component
├── AgentFactory.css       # Main styles
├── index.ts              # Public exports
├── canvas/               # Canvas components
│   ├── FactoryCanvas.tsx     # Main canvas with zoom/pan
│   ├── CanvasBackground.tsx  # Grid background
│   ├── CanvasToolbar.tsx     # Zoom/fit controls
│   ├── ConnectionLine.tsx    # Edge rendering
│   ├── SelectionBox.tsx      # Multi-select box
│   └── MiniMap.tsx           # Overview minimap
├── nodes/                # Node components
│   ├── BaseNode.tsx          # Base node component
│   ├── NodePort.tsx          # Input/output ports
│   ├── AgentNode.tsx         # AI agent node
│   ├── TriggerNode.tsx       # Workflow triggers
│   ├── ActionNode.tsx        # Shell/API actions
│   ├── LogicNode.tsx         # Conditionals/loops
│   ├── SupervisorNode.tsx    # Agent supervision
│   └── MessageNode.tsx       # Inter-agent messaging
├── panels/               # Side panels
│   ├── NodePalette.tsx       # Node library
│   ├── Inspector.tsx         # Node configuration
│   ├── ConsolePanel.tsx      # Execution logs
│   ├── LiveMonitor.tsx       # Agent monitoring
│   ├── AuditLog.tsx          # Audit history
│   └── ApprovalsPanel.tsx    # Approval management
├── builders/             # Configuration builders
│   └── AgentBuilder.tsx      # Agent config dialog
└── dialogs/              # Dialog components
    ├── ImportExportDialog.tsx
    └── TemplateGallery.tsx
```

## Node Types

### Core Nodes

| Node | Icon | Description |
|------|------|-------------|
| **Agent** | Robot | AI agent that processes messages using LLM |
| **Trigger** | Lightning | Starts workflow based on events |
| **Action** | Play | Executes shell commands or API calls |

### Control Flow Nodes

| Node | Icon | Description |
|------|------|-------------|
| **Logic** | Diamond | Controls flow with conditions/loops |
| **Supervisor** | Telescope | Monitors and controls agent behavior |
| **Message** | Chat | Sends messages between agents |

## Adding New Node Types

1. **Create the node component** in `nodes/`:

```tsx
// nodes/MyCustomNode.tsx
import { BaseNodeContainer, type BaseNodeProps } from './BaseNode';

export interface MyCustomNodeData extends BaseNodeData {
  // Your custom data fields
  customField: string;
}

export interface MyCustomNodeProps extends BaseNodeProps {
  data: MyCustomNodeData;
}

export function MyCustomNode(props: MyCustomNodeProps) {
  return (
    <BaseNodeContainer
      {...props}
      title="My Custom Node"
      color="#3498DB"
    >
      <div class="node-content">
        {props.data.customField}
      </div>
    </BaseNodeContainer>
  );
}
```

2. **Register in the node registry** (`nodes/index.ts`):

```tsx
export const NODE_METADATA: Record<NodeType, NodeTypeMetadata> = {
  // ... existing nodes
  mycustom: {
    type: "mycustom",
    label: "My Custom",
    description: "Does something custom",
    icon: "custom-icon",
    color: "#3498DB",
    category: "core",
    defaultSize: { width: 200, height: 140 },
    defaultPorts: {
      inputs: [{ id: "input", label: "In", dataType: "any" }],
      outputs: [{ id: "output", label: "Out", dataType: "any" }],
    },
    resizable: true,
  },
};
```

3. **Update the component registry**:

```tsx
export function getNodeComponent(type: NodeType) {
  switch (type) {
    // ... existing cases
    case "mycustom":
      return MyCustomNode;
  }
}
```

4. **Export from index.ts**:

```tsx
export { MyCustomNode } from "./MyCustomNode";
export type { MyCustomNodeData, MyCustomNodeProps } from "./MyCustomNode";
```

## Keyboard Shortcuts

| Action | Shortcut |
|--------|----------|
| Pan Canvas | Space + Drag |
| Zoom In | Ctrl + = |
| Zoom Out | Ctrl + - |
| Reset Zoom | Ctrl + 0 |
| Fit View | Ctrl + 1 |
| Select All | Ctrl + A |
| Deselect | Escape |
| Delete | Delete |
| Undo | Ctrl + Z |
| Redo | Ctrl + Shift + Z |
| Copy | Ctrl + C |
| Paste | Ctrl + V |
| Save | Ctrl + S |
| Run | F5 |
| Stop | Shift + F5 |
| Toggle Palette | Ctrl + Shift + P |
| Toggle Inspector | Ctrl + Shift + I |
| Toggle Console | Ctrl + ` |

## Services

The factory uses services from `@/services/factory`:

```tsx
import {
  // Workflow CRUD
  createWorkflow,
  getWorkflow,
  updateWorkflow,
  deleteWorkflow,
  
  // Execution
  startExecution,
  stopExecution,
  pauseExecution,
  
  // Approvals
  approveRequest,
  denyRequest,
  
  // Events
  subscribeToExecutionEvents,
  subscribeToApprovalEvents,
} from '@/services/factory';
```

## Styling

The factory uses CSS custom properties for theming:

```css
.agent-factory {
  --factory-bg: var(--jb-canvas);
  --factory-panel-bg: var(--jb-panel);
  --factory-border: var(--jb-border-default);
  --factory-accent: var(--accent-primary);
}
```

## Integration Points

### Activity Bar

The Factory can be accessed via the Activity Bar by adding it as a view:

```tsx
// In ActivityBar configuration
{
  id: "factory",
  viewId: "factory",
  icon: FiZap,
  label: "Agent Factory",
  visible: true,
  order: 6,
  isBuiltin: true,
}
```

### Menu Bar

Add Factory to the View menu:

```tsx
{
  label: "Agent Factory",
  shortcut: "Ctrl+Shift+F",
  action: () => navigate('/factory'),
}
```

### Routes

The factory can be accessed as a dedicated route:

```tsx
<Route path="/factory/:workflowId?" component={FactoryPage} />
```

## Best Practices

1. **Performance**: Use `createMemo` for derived state and avoid unnecessary re-renders
2. **Accessibility**: All interactive elements have keyboard support and ARIA labels
3. **Error Handling**: Wrap operations in try-catch and provide user feedback
4. **State Management**: Use the provided hooks for consistent state management
5. **Testing**: Components are designed to be easily testable with mock data

## Related Documentation

- [Types](../../types/factory.ts) - TypeScript type definitions
- [Services](../../services/factory/) - Backend service integration
- [Hooks](../../hooks/factory/) - React-like hooks for state management
- [Context](../../context/FactoryContext.tsx) - Global factory context
