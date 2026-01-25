import { createSignal, type Component } from "solid-js";

/**
 * Props for the Composer component
 */
interface ComposerProps {
  /** Callback fired when user submits a message */
  onSubmit: (content: string) => void;
  /** Whether input is disabled (e.g., during streaming) */
  disabled?: boolean;
  /** Placeholder text for the input */
  placeholder?: string;
}

/**
 * Composer provides the chat input area with a textarea and send button.
 * Supports Enter to send and Shift+Enter for newlines.
 */
export const Composer: Component<ComposerProps> = (props) => {
  const [content, setContent] = createSignal("");

  const handleSubmit = () => {
    const trimmedContent = content().trim();
    if (trimmedContent && !props.disabled) {
      props.onSubmit(trimmedContent);
      setContent("");
    }
  };

  const handleKeyDown = (e: KeyboardEvent) => {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      handleSubmit();
    }
  };

  const isSubmitDisabled = () => !content().trim() || props.disabled;

  return (
    <div class="border-t border-border bg-background p-4">
      <div class="flex items-end gap-2">
        <div class="relative flex-1">
          <textarea
            value={content()}
            onInput={(e) => setContent(e.currentTarget.value)}
            onKeyDown={handleKeyDown}
            placeholder={props.placeholder ?? "Type a message..."}
            disabled={props.disabled}
            class="w-full resize-none rounded-lg border border-border bg-background px-4 py-2 text-foreground transition-colors placeholder:text-muted-foreground focus:border-ring focus:outline-none focus:ring-2 focus:ring-ring/20 disabled:cursor-not-allowed disabled:opacity-50"
            rows={1}
            aria-label="Message input"
          />
        </div>
        <button
          type="button"
          onClick={handleSubmit}
          disabled={isSubmitDisabled()}
          class="flex h-10 items-center justify-center rounded-lg bg-primary px-4 py-2 text-sm font-medium text-primary-foreground transition-colors hover:bg-primary/90 focus:outline-none focus:ring-2 focus:ring-ring focus:ring-offset-2 disabled:cursor-not-allowed disabled:opacity-50"
          aria-label="Send message"
        >
          Send
        </button>
      </div>
      <p class="mt-2 text-xs text-muted-foreground">
        Press <kbd class="rounded bg-muted px-1 py-0.5 font-mono text-xs">Enter</kbd> to send,{" "}
        <kbd class="rounded bg-muted px-1 py-0.5 font-mono text-xs">Shift+Enter</kbd> for new line
      </p>
    </div>
  );
};
