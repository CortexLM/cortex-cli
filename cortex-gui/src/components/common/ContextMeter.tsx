import { Component, createMemo, Show } from "solid-js";

interface ContextMeterProps {
  inputTokens: number;
  outputTokens: number;
  cachedTokens?: number;
  maxTokens: number;
  onCompactSuggested?: () => void;
}

export const ContextMeter: Component<ContextMeterProps> = (props) => {
  const totalTokens = createMemo(() => props.inputTokens + props.outputTokens);
  const usagePercent = createMemo(() => Math.min(100, (totalTokens() / props.maxTokens) * 100));
  const isWarning = createMemo(() => usagePercent() >= 80);
  const isCritical = createMemo(() => usagePercent() >= 95);

  const formatTokens = (n: number) => {
    if (n >= 1000000) return `${(n / 1000000).toFixed(1)}M`;
    if (n >= 1000) return `${(n / 1000).toFixed(1)}K`;
    return n.toString();
  };

  return (
    <div class="context-meter">
      <div class="flex items-center justify-between mb-1">
        <span class="text-xs font-medium text-[var(--text-secondary)]">Context Usage</span>
        <span
          class={`text-xs font-medium ${
            isCritical()
              ? "text-red-400"
              : isWarning()
                ? "text-yellow-400"
                : "text-[var(--text-secondary)]"
          }`}
        >
          {usagePercent().toFixed(0)}%
        </span>
      </div>

      <div class="h-2 rounded-full bg-[var(--bg-tertiary)] overflow-hidden">
        <div
          class={`h-full rounded-full transition-all duration-300 ${
            isCritical() ? "bg-red-500" : isWarning() ? "bg-yellow-500" : "bg-[var(--accent-color)]"
          }`}
          style={{ width: `${usagePercent()}%` }}
        />
      </div>

      <div class="flex items-center justify-between mt-2 text-xs text-[var(--text-secondary)]">
        <div class="flex items-center gap-3">
          <span class="flex items-center gap-1">
            <span class="w-2 h-2 rounded-full bg-blue-400" />
            <span>In: {formatTokens(props.inputTokens)}</span>
          </span>
          <span class="flex items-center gap-1">
            <span class="w-2 h-2 rounded-full bg-green-400" />
            <span>Out: {formatTokens(props.outputTokens)}</span>
          </span>
          <Show when={props.cachedTokens && props.cachedTokens > 0}>
            <span class="flex items-center gap-1">
              <span class="w-2 h-2 rounded-full bg-purple-400" />
              <span>Cached: {formatTokens(props.cachedTokens || 0)}</span>
            </span>
          </Show>
        </div>
        <span>
          {formatTokens(totalTokens())} / {formatTokens(props.maxTokens)}
        </span>
      </div>

      <Show when={isWarning() && !isCritical() && props.onCompactSuggested}>
        <button
          onClick={() => props.onCompactSuggested?.()}
          class="mt-2 w-full py-1.5 px-3 rounded text-xs bg-yellow-500/10 text-yellow-400 hover:bg-yellow-500/20 transition-colors"
        >
          Context is filling up. Consider compacting.
        </button>
      </Show>

      <Show when={isCritical() && props.onCompactSuggested}>
        <button
          onClick={() => props.onCompactSuggested?.()}
          class="mt-2 w-full py-1.5 px-3 rounded text-xs bg-red-500/10 text-red-400 hover:bg-red-500/20 transition-colors animate-pulse"
        >
          Context nearly full! Compact now to continue.
        </button>
      </Show>
    </div>
  );
};
