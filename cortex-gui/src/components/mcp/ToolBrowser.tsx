/**
 * ToolBrowser component
 *
 * Displays available tools from an MCP server with
 * expandable details and input schema preview.
 */

import { createSignal, For, Show, type Component } from "solid-js";
import type { McpServer, McpTool } from "../../lib/bindings";

/**
 * Props for the ToolBrowser component
 */
interface ToolBrowserProps {
  /** Server whose tools to display */
  server: McpServer;
  /** Optional maximum height for the tool list */
  maxHeight?: number;
}

/**
 * Chevron icon for expandable items
 */
interface ChevronIconProps {
  expanded: boolean;
}

const ChevronIcon: Component<ChevronIconProps> = (props) => (
  <svg
    xmlns="http://www.w3.org/2000/svg"
    width="14"
    height="14"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="2"
    stroke-linecap="round"
    stroke-linejoin="round"
    class={`transition-transform duration-200 ${props.expanded ? "rotate-90" : ""}`}
    aria-hidden="true"
  >
    <polyline points="9 18 15 12 9 6" />
  </svg>
);

/**
 * Individual tool item with expandable schema
 */
interface ToolItemProps {
  tool: McpTool;
  isExpanded: boolean;
  onToggle: () => void;
}

const ToolItem: Component<ToolItemProps> = (props) => {
  /**
   * Format the input schema for display
   */
  const formattedSchema = () => {
    if (!props.tool.inputSchema) {
      return null;
    }
    try {
      return JSON.stringify(props.tool.inputSchema, null, 2);
    } catch {
      return "Invalid schema format";
    }
  };

  return (
    <div class="border-t border-border">
      <button
        class="flex w-full items-center justify-between px-4 py-3 text-left transition-colors hover:bg-accent focus:bg-accent focus:outline-none"
        onClick={() => props.onToggle()}
        aria-expanded={props.isExpanded}
        aria-controls={`tool-schema-${props.tool.name}`}
      >
        <div class="min-w-0 flex-1">
          <p class="truncate font-mono text-sm text-foreground">{props.tool.name}</p>
          <Show when={props.tool.description}>
            <p class="mt-0.5 truncate text-xs text-muted-foreground">{props.tool.description}</p>
          </Show>
        </div>
        <ChevronIcon expanded={props.isExpanded} />
      </button>

      <Show when={props.isExpanded && props.tool.inputSchema}>
        <div id={`tool-schema-${props.tool.name}`} class="border-t border-border bg-muted/50">
          <div class="px-4 py-2">
            <p class="mb-2 text-xs font-medium text-muted-foreground">Input Schema</p>
            <pre class="max-h-60 overflow-auto rounded bg-background p-3 font-mono text-xs text-foreground">
              {formattedSchema()}
            </pre>
          </div>
        </div>
      </Show>

      <Show when={props.isExpanded && !props.tool.inputSchema}>
        <div
          id={`tool-schema-${props.tool.name}`}
          class="border-t border-border bg-muted/50 px-4 py-3"
        >
          <p class="text-xs text-muted-foreground">No input schema defined for this tool.</p>
        </div>
      </Show>
    </div>
  );
};

/**
 * Empty state when no tools are available
 */
const EmptyToolsState: Component = () => (
  <div class="flex flex-col items-center justify-center py-8 text-center">
    <svg
      xmlns="http://www.w3.org/2000/svg"
      width="32"
      height="32"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="1.5"
      stroke-linecap="round"
      stroke-linejoin="round"
      class="mb-2 text-muted-foreground/50"
      aria-hidden="true"
    >
      <path d="M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.77-3.77a6 6 0 0 1-7.94 7.94l-6.91 6.91a2.12 2.12 0 0 1-3-3l6.91-6.91a6 6 0 0 1 7.94-7.94l-3.76 3.76z" />
    </svg>
    <p class="text-sm text-muted-foreground">No tools available</p>
  </div>
);

/**
 * ToolBrowser displays all tools from an MCP server.
 *
 * Features:
 * - Lists all available tools with name and description
 * - Expandable details showing input schema as JSON
 * - Smooth expand/collapse animations
 * - Empty state for servers with no tools
 * - Scrollable container with configurable max height
 * - Accessible keyboard navigation
 *
 * @example
 * ```tsx
 * <ToolBrowser server={selectedServer} maxHeight={240} />
 * ```
 */
export const ToolBrowser: Component<ToolBrowserProps> = (props) => {
  const [expandedTool, setExpandedTool] = createSignal<string | null>(null);

  /**
   * Toggle expansion state for a tool
   */
  const toggleTool = (toolName: string) => {
    if (expandedTool() === toolName) {
      setExpandedTool(null);
    } else {
      setExpandedTool(toolName);
    }
  };

  const maxHeightStyle = () => {
    const height = props.maxHeight ?? 240;
    return `max-height: ${height}px`;
  };

  return (
    <div class="border-t border-border">
      <div class="px-4 py-3">
        <h3 class="text-sm font-medium text-muted-foreground">
          Available Tools
          <Show when={props.server.tools.length > 0}>
            <span class="ml-2 text-xs">({props.server.tools.length})</span>
          </Show>
        </h3>
      </div>

      <Show when={props.server.tools.length > 0} fallback={<EmptyToolsState />}>
        <div
          class="overflow-auto"
          style={maxHeightStyle()}
          role="list"
          aria-label="Available tools"
        >
          <For each={props.server.tools}>
            {(tool) => (
              <ToolItem
                tool={tool}
                isExpanded={expandedTool() === tool.name}
                onToggle={() => toggleTool(tool.name)}
              />
            )}
          </For>
        </div>
      </Show>
    </div>
  );
};
