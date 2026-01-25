import { Collapsible } from "@kobalte/core/collapsible";
import { createSignal, Show, type Component } from "solid-js";

/**
 * Props for the ToolOutput component
 */
export interface ToolOutputProps {
  /** The output content to display */
  content: string;
  /** Whether the output should be syntax highlighted as code */
  isCode?: boolean;
  /** Maximum height before scrolling (in pixels) */
  maxHeight?: number;
  /** Threshold for auto-collapsing long outputs (in characters) */
  collapseThreshold?: number;
  /** Whether the output starts collapsed */
  defaultCollapsed?: boolean;
  /** Optional additional CSS classes */
  class?: string;
}

/** Default maximum height for scrollable output */
const DEFAULT_MAX_HEIGHT = 400;

/** Default character threshold for auto-collapsing */
const DEFAULT_COLLAPSE_THRESHOLD = 1000;

/**
 * Copy to clipboard utility
 *
 * @param text - Text to copy
 * @returns Promise that resolves when copy is complete
 */
async function copyToClipboard(text: string): Promise<void> {
  if (navigator.clipboard && window.isSecureContext) {
    await navigator.clipboard.writeText(text);
  } else {
    // Fallback for non-secure contexts
    const textArea = document.createElement("textarea");
    textArea.value = text;
    textArea.style.position = "fixed";
    textArea.style.left = "-999999px";
    textArea.style.top = "-999999px";
    document.body.appendChild(textArea);
    textArea.focus();
    textArea.select();
    document.execCommand("copy");
    textArea.remove();
  }
}

/**
 * Copy button component
 */
const CopyButton: Component<{ text: string }> = (props) => {
  const [copied, setCopied] = createSignal(false);

  const handleCopy = async () => {
    try {
      await copyToClipboard(props.text);
      setCopied(true);
      setTimeout(() => setCopied(false), 2000);
    } catch (error) {
      // Log error for debugging without exposing to user
      console.error("Failed to copy to clipboard:", error);
    }
  };

  return (
    <button
      type="button"
      onClick={handleCopy}
      class="inline-flex items-center gap-1 rounded-md px-2 py-1 text-xs font-medium text-muted-foreground transition-colors hover:bg-muted hover:text-foreground focus:outline-none focus:ring-2 focus:ring-ring focus:ring-offset-2"
      aria-label={copied() ? "Copied to clipboard" : "Copy to clipboard"}
    >
      <Show
        when={copied()}
        fallback={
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
            aria-hidden="true"
          >
            <rect width="14" height="14" x="8" y="8" rx="2" ry="2" />
            <path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2" />
          </svg>
        }
      >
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
          class="text-green-600 dark:text-green-400"
          aria-hidden="true"
        >
          <path d="M20 6 9 17l-5-5" />
        </svg>
      </Show>
      <span>{copied() ? "Copied!" : "Copy"}</span>
    </button>
  );
};

/**
 * ToolOutput displays the result of a tool execution with features for handling large outputs.
 *
 * Features:
 * - Syntax highlighting for code output
 * - Scrollable container for long outputs
 * - Copy button for easy clipboard access
 * - Collapsible for very long outputs
 * - Dark mode support
 *
 * @example
 * ```tsx
 * <ToolOutput content={outputText} isCode maxHeight={300} />
 * ```
 */
export const ToolOutput: Component<ToolOutputProps> = (props) => {
  const maxHeight = () => props.maxHeight ?? DEFAULT_MAX_HEIGHT;
  const collapseThreshold = () => props.collapseThreshold ?? DEFAULT_COLLAPSE_THRESHOLD;

  const shouldCollapse = () => props.content.length > collapseThreshold();
  const defaultExpanded = () => props.defaultCollapsed !== true && !shouldCollapse();

  const [expanded, setExpanded] = createSignal(defaultExpanded());

  const lineCount = () => props.content.split("\n").length;
  const charCount = () => props.content.length;

  const outputContent = () => (
    <div
      class="relative overflow-auto rounded-md bg-muted/50 font-mono text-sm"
      style={{ "max-height": `${maxHeight()}px` }}
    >
      <pre
        class={`p-3 ${props.isCode ? "whitespace-pre" : "whitespace-pre-wrap"}`}
        role="region"
        aria-label="Tool output"
      >
        <code>{props.content}</code>
      </pre>
    </div>
  );

  return (
    <div class={`space-y-2 ${props.class ?? ""}`}>
      {/* Header with copy button and stats */}
      <div class="flex items-center justify-between">
        <span class="text-xs text-muted-foreground">
          {lineCount()} {lineCount() === 1 ? "line" : "lines"} • {charCount().toLocaleString()}{" "}
          characters
        </span>
        <CopyButton text={props.content} />
      </div>

      {/* Collapsible output for large content */}
      <Show when={shouldCollapse()} fallback={outputContent()}>
        <Collapsible open={expanded()} onOpenChange={setExpanded}>
          <Collapsible.Trigger class="flex w-full items-center gap-2 rounded-md border border-border bg-card px-3 py-2 text-sm text-card-foreground transition-colors hover:bg-muted/50">
            <span
              class={`transform transition-transform duration-200 ${expanded() ? "rotate-90" : ""}`}
              aria-hidden="true"
            >
              ▶
            </span>
            <span>{expanded() ? "Collapse output" : "Expand output"}</span>
            <span class="ml-auto text-xs text-muted-foreground">
              ({charCount().toLocaleString()} characters)
            </span>
          </Collapsible.Trigger>
          <Collapsible.Content class="mt-2 overflow-hidden data-[closed]:animate-collapsible-up data-[expanded]:animate-collapsible-down">
            {outputContent()}
          </Collapsible.Content>
        </Collapsible>
      </Show>
    </div>
  );
};

/**
 * Format bytes into human-readable string
 */
export function formatBytes(bytes: number): string {
  if (bytes === 0) return "0 B";
  const k = 1024;
  const sizes = ["B", "KB", "MB", "GB"];
  const i = Math.floor(Math.log(bytes) / Math.log(k));
  return `${parseFloat((bytes / Math.pow(k, i)).toFixed(1))} ${sizes[i]}`;
}

/**
 * Truncate output to a maximum length with ellipsis
 */
export function truncateOutput(output: string, maxLength: number): string {
  if (output.length <= maxLength) {
    return output;
  }
  return output.slice(0, maxLength) + "\n... (truncated)";
}
