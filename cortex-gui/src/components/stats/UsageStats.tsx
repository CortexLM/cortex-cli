import { Component, Show } from "solid-js";

interface UsageStatsProps {
  sessionId: string;
  turnCount: number;
  inputTokens: number;
  outputTokens: number;
  cachedTokens?: number;
  toolCalls: number;
  startTime?: number;
  model?: string;
}

export const UsageStats: Component<UsageStatsProps> = (props) => {
  const formatDuration = (startTime?: number) => {
    if (!startTime) return "--";
    const seconds = Math.floor((Date.now() - startTime) / 1000);
    if (seconds < 60) return `${seconds}s`;
    if (seconds < 3600) return `${Math.floor(seconds / 60)}m ${seconds % 60}s`;
    const hours = Math.floor(seconds / 3600);
    const mins = Math.floor((seconds % 3600) / 60);
    return `${hours}h ${mins}m`;
  };

  const formatNumber = (n: number) => {
    if (n >= 1000000) return `${(n / 1000000).toFixed(2)}M`;
    if (n >= 1000) return `${(n / 1000).toFixed(1)}K`;
    return n.toString();
  };

  const estimateCost = () => {
    // Rough estimate based on Claude pricing
    const inputCost = (props.inputTokens / 1000000) * 3; // $3/1M input
    const outputCost = (props.outputTokens / 1000000) * 15; // $15/1M output
    const cachedDiscount = ((props.cachedTokens || 0) / 1000000) * 2.7; // 90% discount
    const total = inputCost + outputCost - cachedDiscount;
    return total < 0.01 ? "<$0.01" : `$${total.toFixed(2)}`;
  };

  return (
    <div class="usage-stats p-4 rounded-lg bg-[var(--bg-secondary)] border border-[var(--border-color)]">
      <h3 class="text-sm font-medium text-[var(--text-primary)] mb-3">Session Statistics</h3>

      <div class="grid grid-cols-2 gap-3 text-sm">
        <div class="stat-item">
          <span class="text-[var(--text-secondary)]">Duration</span>
          <span class="text-[var(--text-primary)] font-medium">
            {formatDuration(props.startTime)}
          </span>
        </div>

        <div class="stat-item">
          <span class="text-[var(--text-secondary)]">Turns</span>
          <span class="text-[var(--text-primary)] font-medium">{props.turnCount}</span>
        </div>

        <div class="stat-item">
          <span class="text-[var(--text-secondary)]">Input Tokens</span>
          <span class="text-[var(--text-primary)] font-medium">
            {formatNumber(props.inputTokens)}
          </span>
        </div>

        <div class="stat-item">
          <span class="text-[var(--text-secondary)]">Output Tokens</span>
          <span class="text-[var(--text-primary)] font-medium">
            {formatNumber(props.outputTokens)}
          </span>
        </div>

        <Show when={props.cachedTokens && props.cachedTokens > 0}>
          <div class="stat-item">
            <span class="text-[var(--text-secondary)]">Cached Tokens</span>
            <span class="text-purple-400 font-medium">{formatNumber(props.cachedTokens || 0)}</span>
          </div>
        </Show>

        <div class="stat-item">
          <span class="text-[var(--text-secondary)]">Tool Calls</span>
          <span class="text-[var(--text-primary)] font-medium">{props.toolCalls}</span>
        </div>

        <div class="stat-item">
          <span class="text-[var(--text-secondary)]">Est. Cost</span>
          <span class="text-green-400 font-medium">{estimateCost()}</span>
        </div>

        <Show when={props.model}>
          <div class="stat-item col-span-2">
            <span class="text-[var(--text-secondary)]">Model</span>
            <span class="text-[var(--text-primary)] font-medium">{props.model}</span>
          </div>
        </Show>
      </div>

      <style>{`
                .stat-item {
                    display: flex;
                    flex-direction: column;
                    gap: 2px;
                }
            `}</style>
    </div>
  );
};
