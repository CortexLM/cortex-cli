import { Show, type Component } from "solid-js";
import { AgentSwitcher } from "../agents";

interface ModelInfo {
  name: string;
  id: string;
}

interface TokenInfo {
  used: number;
  limit: number;
}

type ConnectionStatus = "ready" | "streaming" | "error" | "connecting";

interface StatusBarProps {
  model?: ModelInfo;
  tokens?: TokenInfo;
  status?: ConnectionStatus;
  sessionId?: string;
}

const STATUS_DISPLAY: Record<ConnectionStatus, { label: string; colorClass: string }> = {
  ready: { label: "Ready", colorClass: "text-green-500" },
  streaming: { label: "Streaming", colorClass: "text-blue-500" },
  error: { label: "Error", colorClass: "text-destructive" },
  connecting: { label: "Connecting", colorClass: "text-yellow-500" },
};

const formatTokenCount = (count: number): string => {
  if (count >= 1000) {
    return `${(count / 1000).toFixed(1)}k`;
  }
  return count.toString();
};

export const StatusBar: Component<StatusBarProps> = (props) => {
  const modelName = (): string => props.model?.name ?? "claude-3.5-sonnet";
  const tokensUsed = (): number => props.tokens?.used ?? 0;
  const tokensLimit = (): number => props.tokens?.limit ?? 100000;
  const currentStatus = (): ConnectionStatus => props.status ?? "ready";

  const statusDisplay = () => STATUS_DISPLAY[currentStatus()];

  return (
    <footer
      class="flex h-7 items-center justify-between border-t border-border bg-card px-4 text-xs text-muted-foreground"
      role="status"
      aria-label="Application status bar"
    >
      <div class="flex items-center gap-4">
        <div class="flex items-center gap-1.5" title={`Model: ${modelName()}`}>
          <span class="font-medium">Model:</span>
          <span class="font-mono">{modelName()}</span>
        </div>

        <div class="h-3 w-px bg-border" aria-hidden="true" />

        <div
          class="flex items-center gap-1.5"
          title={`Tokens: ${tokensUsed()} used of ${tokensLimit()} limit`}
        >
          <span class="font-medium">Tokens:</span>
          <span class="font-mono">
            {formatTokenCount(tokensUsed())}/{formatTokenCount(tokensLimit())}
          </span>
        </div>

        <div class="h-3 w-px bg-border" aria-hidden="true" />

        <div class="flex items-center gap-1.5">
          <span class="font-medium">Status:</span>
          <span class={`font-medium ${statusDisplay().colorClass}`}>{statusDisplay().label}</span>
        </div>

        <Show when={props.sessionId}>
          <div class="h-3 w-px bg-border" aria-hidden="true" />
          <AgentSwitcher sessionId={props.sessionId!} />
        </Show>
      </div>

      <div class="flex items-center gap-3 text-muted-foreground/70">
        <span title="New Session">
          <kbd class="rounded bg-muted px-1.5 py-0.5 font-mono text-[10px]">⌘N</kbd>
          <span class="ml-1">New</span>
        </span>
        <span title="Toggle Context Panel">
          <kbd class="rounded bg-muted px-1.5 py-0.5 font-mono text-[10px]">⌘B</kbd>
          <span class="ml-1">Panel</span>
        </span>
        <span title="Command Palette">
          <kbd class="rounded bg-muted px-1.5 py-0.5 font-mono text-[10px]">⌘K</kbd>
          <span class="ml-1">Commands</span>
        </span>
      </div>
    </footer>
  );
};
