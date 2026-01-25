import type { Component } from "solid-js";

/**
 * Props for the StreamingText component
 */
interface StreamingTextProps {
  /** The text content to display */
  content: string;
  /** Whether the text is currently streaming */
  isStreaming?: boolean;
}

/**
 * StreamingText displays text content with an optional animated cursor
 * to indicate that content is still being streamed.
 */
export const StreamingText: Component<StreamingTextProps> = (props) => {
  return (
    <span class="whitespace-pre-wrap break-words">
      {props.content}
      {props.isStreaming && (
        <span
          class="ml-0.5 inline-block h-4 w-2 animate-pulse bg-foreground"
          role="status"
          aria-label="Loading content"
        />
      )}
    </span>
  );
};
