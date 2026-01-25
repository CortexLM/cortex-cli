import { createVirtualizer } from "@tanstack/solid-virtual";
import { createEffect, createSignal, For, Show, type Component } from "solid-js";
import type { MessageWithParts } from "../../lib/bindings";
import { AssistantMessage } from "./AssistantMessage";
import { StreamingText } from "./StreamingText";
import { UserMessage } from "./UserMessage";
import type { ToolExecution } from "./ToolCallBadge";

/**
 * Props for the MessageList component
 */
interface MessageListProps {
  /** Array of messages to display */
  messages: MessageWithParts[];
  /** Whether a response is currently streaming */
  isStreaming?: boolean;
  /** Content for the streaming message */
  streamingContent?: string;
  /** Model name for the streaming message */
  streamingModel?: string;
  /** Thinking content for the streaming message */
  streamingThinking?: string;
}

/**
 * Extracts text content from a MessageWithParts
 */
function extractTextContent(message: MessageWithParts): string {
  const textParts = message.parts
    .filter((indexedPart) => indexedPart.part.type === "text")
    .map((indexedPart) => {
      if (indexedPart.part.type === "text") {
        return indexedPart.part.content;
      }
      return "";
    });

  return textParts.join("\n");
}

/**
 * Extracts reasoning/thinking content from a MessageWithParts
 */
function extractThinkingContent(message: MessageWithParts): string | undefined {
  const reasoningParts = message.parts
    .filter((indexedPart) => indexedPart.part.type === "reasoning")
    .map((indexedPart) => {
      if (indexedPart.part.type === "reasoning") {
        return indexedPart.part.content;
      }
      return "";
    });

  return reasoningParts.length > 0 ? reasoningParts.join("\n") : undefined;
}

/**
 * Extracts tool execution data from a MessageWithParts
 */
function extractToolCalls(message: MessageWithParts): ToolExecution[] {
  return message.parts
    .filter((indexedPart) => indexedPart.part.type === "tool")
    .map((indexedPart) => {
      if (indexedPart.part.type === "tool") {
        return {
          callId: indexedPart.part.call_id,
          name: indexedPart.part.name,
          state: indexedPart.part.state,
        };
      }
      return null;
    })
    .filter((tool): tool is ToolExecution => tool !== null);
}

/**
 * Auto-scroll threshold in pixels from bottom
 */
const AUTO_SCROLL_THRESHOLD = 100;

/**
 * Default estimated row height for virtualization
 */
const ESTIMATED_ROW_HEIGHT = 100;

/**
 * Number of items to render outside visible area
 */
const OVERSCAN_COUNT = 5;

/**
 * MessageList renders a virtualized list of chat messages.
 * Uses @tanstack/solid-virtual for efficient rendering of long conversations.
 * Supports auto-scrolling on new messages and streaming content.
 */
export const MessageList: Component<MessageListProps> = (props) => {
  let containerRef: HTMLDivElement | undefined;
  const [autoScroll, setAutoScroll] = createSignal(true);

  const totalCount = () => props.messages.length + (props.isStreaming ? 1 : 0);

  const virtualizer = createVirtualizer({
    get count() {
      return totalCount();
    },
    getScrollElement: () => containerRef ?? null,
    estimateSize: () => ESTIMATED_ROW_HEIGHT,
    overscan: OVERSCAN_COUNT,
  });

  // Auto-scroll to bottom on new messages when user hasn't scrolled up
  createEffect(() => {
    const count = totalCount();
    if (autoScroll() && count > 0 && containerRef) {
      // Use requestAnimationFrame to ensure DOM has updated
      requestAnimationFrame(() => {
        virtualizer.scrollToIndex(count - 1, { align: "end" });
      });
    }
  });

  const handleScroll = (e: Event) => {
    const target = e.currentTarget as HTMLDivElement;
    const { scrollTop, scrollHeight, clientHeight } = target;
    const distanceFromBottom = scrollHeight - scrollTop - clientHeight;

    // Enable auto-scroll when user scrolls near the bottom
    setAutoScroll(distanceFromBottom < AUTO_SCROLL_THRESHOLD);
  };

  const renderMessage = (index: number) => {
    // Check if this is the streaming message placeholder
    if (index >= props.messages.length) {
      return (
        <div class="flex px-4 py-2" role="article" aria-label="Assistant message streaming">
          <div class="max-w-[80%] space-y-2">
            <div class="flex items-center gap-2 text-xs text-muted-foreground">
              <span aria-hidden="true">🤖</span>
              <span>{props.streamingModel ?? "Assistant"}</span>
            </div>
            <Show when={props.streamingThinking}>
              <div class="rounded-lg bg-muted/50 p-2 text-sm text-muted-foreground">
                <span aria-hidden="true">💭</span> Thinking...
              </div>
            </Show>
            <div class="rounded-lg bg-card px-4 py-3 text-card-foreground shadow-sm">
              <StreamingText content={props.streamingContent ?? ""} isStreaming={true} />
            </div>
          </div>
        </div>
      );
    }

    const message = props.messages[index];
    if (!message) return null;

    const content = extractTextContent(message);
    const thinking = extractThinkingContent(message);
    const toolCalls = extractToolCalls(message);
    const timestamp = message.created_at ? new Date(message.created_at) : undefined;

    if (message.role === "user") {
      return <UserMessage content={content} timestamp={timestamp} />;
    }

    if (message.role === "assistant") {
      return (
        <AssistantMessage
          content={content}
          model={message.model_id ?? undefined}
          thinking={thinking}
          toolCalls={toolCalls.length > 0 ? toolCalls : undefined}
          timestamp={timestamp}
        />
      );
    }

    // System messages or other roles - render as plain text
    return <div class="px-4 py-2 text-center text-sm text-muted-foreground">{content}</div>;
  };

  return (
    <div
      ref={containerRef}
      class="flex-1 overflow-y-auto"
      onScroll={handleScroll}
      role="log"
      aria-label="Chat messages"
      aria-live="polite"
    >
      <div
        style={{
          height: `${virtualizer.getTotalSize()}px`,
          width: "100%",
          position: "relative",
        }}
      >
        <For each={virtualizer.getVirtualItems()}>
          {(virtualRow) => (
            <div
              data-index={virtualRow.index}
              ref={(el) => {
                // Measure actual element size for better virtualization
                queueMicrotask(() => virtualizer.measureElement(el));
              }}
              style={{
                position: "absolute",
                top: 0,
                left: 0,
                width: "100%",
                transform: `translateY(${virtualRow.start}px)`,
              }}
            >
              {renderMessage(virtualRow.index)}
            </div>
          )}
        </For>
      </div>

      {/* Empty state */}
      <Show when={props.messages.length === 0 && !props.isStreaming}>
        <div class="flex h-full items-center justify-center p-8 text-center text-muted-foreground">
          <div>
            <p class="text-lg font-medium">No messages yet</p>
            <p class="mt-1 text-sm">Start a conversation to see messages here</p>
          </div>
        </div>
      </Show>
    </div>
  );
};
