import { Collapsible } from "@kobalte/core/collapsible";
import { createSignal, type Component } from "solid-js";

/**
 * Props for the ThinkingDisplay component
 */
interface ThinkingDisplayProps {
  /** The thinking/reasoning content to display */
  content: string;
  /** Whether the section starts expanded */
  defaultExpanded?: boolean;
}

/**
 * ThinkingDisplay renders a collapsible section showing AI reasoning/thinking content.
 * Uses Kobalte Collapsible for accessible expand/collapse behavior.
 */
export const ThinkingDisplay: Component<ThinkingDisplayProps> = (props) => {
  const [expanded, setExpanded] = createSignal(props.defaultExpanded ?? false);

  return (
    <Collapsible open={expanded()} onOpenChange={setExpanded}>
      <Collapsible.Trigger class="flex w-full items-center gap-2 rounded-md px-2 py-1 text-sm text-muted-foreground transition-colors hover:bg-muted/50 hover:text-foreground">
        <span aria-hidden="true">💭</span>
        <span>Thinking...</span>
        <span
          class={`ml-auto transform transition-transform duration-200 ${
            expanded() ? "rotate-90" : ""
          }`}
          aria-hidden="true"
        >
          ▶
        </span>
      </Collapsible.Trigger>
      <Collapsible.Content class="mt-2 overflow-hidden rounded-lg bg-muted/50 p-3 text-sm data-[closed]:animate-collapsible-up data-[expanded]:animate-collapsible-down">
        <p class="whitespace-pre-wrap text-muted-foreground">{props.content}</p>
      </Collapsible.Content>
    </Collapsible>
  );
};
