import { For, Show, type Component } from "solid-js";
import { StreamingText } from "./StreamingText";
import { ThinkingDisplay } from "./ThinkingDisplay";
import { ToolCallBadge, type ToolExecution } from "./ToolCallBadge";

/**
 * Props for the AssistantMessage component
 */
interface AssistantMessageProps {
  /** The message content text */
  content: string;
  /** Optional model name/identifier */
  model?: string;
  /** Whether content is actively streaming */
  isStreaming?: boolean;
  /** Optional thinking/reasoning content */
  thinking?: string;
  /** Optional list of tool executions */
  toolCalls?: ToolExecution[];
  /** Optional timestamp for the message */
  timestamp?: Date;
}

/**
 * AssistantMessage renders an AI assistant's chat message with support for:
 * - Model identification badge
 * - Collapsible thinking/reasoning section
 * - Streaming text with cursor animation
 * - Tool call status badges
 */
export const AssistantMessage: Component<AssistantMessageProps> = (props) => {
  const formattedTime = () => {
    if (!props.timestamp) return null;
    return props.timestamp.toLocaleTimeString(undefined, {
      hour: "2-digit",
      minute: "2-digit",
    });
  };

  return (
    <div class="flex px-4 py-2" role="article" aria-label="Assistant message">
      <div class="max-w-[80%] space-y-2">
        {/* Model badge header */}
        <div class="flex items-center gap-2 text-xs text-muted-foreground">
          <span aria-hidden="true">🤖</span>
          <span>{props.model ?? "Assistant"}</span>
          <Show when={props.timestamp}>
            <span class="ml-auto">{formattedTime()}</span>
          </Show>
        </div>

        {/* Thinking section (collapsible) */}
        <Show when={props.thinking}>
          <ThinkingDisplay content={props.thinking!} />
        </Show>

        {/* Main content */}
        <div class="rounded-lg bg-card px-4 py-3 text-card-foreground shadow-sm">
          <div class="prose prose-sm max-w-none dark:prose-invert">
            <StreamingText content={props.content} isStreaming={props.isStreaming} />
          </div>
        </div>

        {/* Tool calls */}
        <Show when={props.toolCalls && props.toolCalls.length > 0}>
          <div class="flex flex-wrap gap-2">
            <For each={props.toolCalls}>{(tool) => <ToolCallBadge tool={tool} />}</For>
          </div>
        </Show>
      </div>
    </div>
  );
};
