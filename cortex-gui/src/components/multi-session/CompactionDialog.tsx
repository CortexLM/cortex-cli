/**
 * CompactionDialog component
 *
 * Modal dialog for context window compaction.
 * Allows users to summarize older messages to free up context space.
 */

import { Dialog } from "@kobalte/core/dialog";
import { createSignal, type Component } from "solid-js";

/**
 * Props for the CompactionDialog component
 */
interface CompactionDialogProps {
  /** Whether the dialog is open */
  open: boolean;
  /** Callback when open state changes */
  onOpenChange: (open: boolean) => void;
  /** Current number of tokens used */
  currentTokens: number;
  /** Maximum tokens allowed in context window */
  maxTokens: number;
  /** Total number of messages in the session */
  messageCount: number;
  /** Callback to perform compaction */
  onCompact: (keepMessages: number) => Promise<void>;
}

/**
 * Calculate percentage usage with bounds checking
 */
const calculateUsagePercent = (current: number, max: number): number => {
  if (max <= 0) {
    return 0;
  }
  const percent = Math.round((current / max) * 100);
  return Math.min(100, Math.max(0, percent));
};

/**
 * Get color class based on usage percentage
 */
const getUsageColorClass = (percent: number): string => {
  if (percent > 90) {
    return "bg-red-500";
  }
  if (percent > 70) {
    return "bg-yellow-500";
  }
  return "bg-green-500";
};

/**
 * Format number with locale-appropriate separators
 */
const formatNumber = (num: number): string => {
  return num.toLocaleString();
};

/**
 * CompactionDialog provides UI for managing context window size.
 *
 * Features:
 * - Visual token usage indicator with color coding
 * - Slider to select how many recent messages to preserve
 * - Calculation of messages to be summarized
 * - Warning about irreversible nature of compaction
 * - Loading state during compaction operation
 */
export const CompactionDialog: Component<CompactionDialogProps> = (props) => {
  const [keepMessages, setKeepMessages] = createSignal(10);
  const [isCompacting, setIsCompacting] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);

  /**
   * Calculate current usage percentage
   */
  const usagePercent = (): number => {
    return calculateUsagePercent(props.currentTokens, props.maxTokens);
  };

  /**
   * Calculate number of messages to be summarized
   */
  const messagesToSummarize = (): number => {
    return Math.max(0, props.messageCount - keepMessages());
  };

  /**
   * Maximum value for the keep messages slider
   */
  const maxKeepMessages = (): number => {
    return Math.min(props.messageCount, 50);
  };

  /**
   * Reset dialog state
   */
  const resetState = (): void => {
    setKeepMessages(10);
    setIsCompacting(false);
    setError(null);
  };

  /**
   * Handle dialog open state change
   */
  const handleOpenChange = (open: boolean): void => {
    if (!open) {
      resetState();
    }
    props.onOpenChange(open);
  };

  /**
   * Handle compaction action
   */
  const handleCompact = async (): Promise<void> => {
    setIsCompacting(true);
    setError(null);

    try {
      await props.onCompact(keepMessages());
      handleOpenChange(false);
    } catch (err) {
      const errorMessage = err instanceof Error ? err.message : "Compaction failed";
      setError(errorMessage);
    } finally {
      setIsCompacting(false);
    }
  };

  /**
   * Handle slider input change
   */
  const handleSliderChange = (e: Event): void => {
    const target = e.currentTarget as HTMLInputElement;
    setKeepMessages(parseInt(target.value, 10));
  };

  return (
    <Dialog open={props.open} onOpenChange={handleOpenChange}>
      <Dialog.Portal>
        <Dialog.Overlay class="fixed inset-0 bg-black/50 z-40" />
        <Dialog.Content class="fixed left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 rounded-lg border border-border bg-background p-6 w-[450px] z-50 shadow-lg">
          <Dialog.Title class="text-lg font-semibold">Compact Context Window</Dialog.Title>
          <Dialog.Description class="mt-2 text-sm text-muted-foreground">
            Your context is {usagePercent()}% full. Compacting will summarize older messages to free
            up space.
          </Dialog.Description>

          {/* Token usage bar */}
          <div class="mt-4">
            <div class="flex justify-between text-xs text-muted-foreground mb-1">
              <span>{formatNumber(props.currentTokens)} tokens used</span>
              <span>{formatNumber(props.maxTokens)} max</span>
            </div>
            <div
              class="h-3 rounded-full bg-muted overflow-hidden"
              role="progressbar"
              aria-valuenow={usagePercent()}
              aria-valuemin={0}
              aria-valuemax={100}
              aria-label="Token usage"
            >
              <div
                class={`h-full transition-all duration-300 ${getUsageColorClass(usagePercent())}`}
                style={{ width: `${usagePercent()}%` }}
              />
            </div>
          </div>

          {/* Keep messages slider */}
          <div class="mt-6">
            <label for="keep-messages-slider" class="block text-sm font-medium mb-2">
              Keep last {keepMessages()} messages verbatim
            </label>
            <input
              id="keep-messages-slider"
              type="range"
              min={1}
              max={maxKeepMessages()}
              value={keepMessages()}
              onInput={handleSliderChange}
              class="w-full accent-primary"
              disabled={isCompacting()}
            />
            <p class="mt-1 text-xs text-muted-foreground">
              {messagesToSummarize()} message{messagesToSummarize() !== 1 ? "s" : ""} will be
              summarized
            </p>
          </div>

          {/* Warning */}
          <div class="mt-4 p-3 rounded-md bg-yellow-500/10 border border-yellow-500/20">
            <p class="text-sm text-yellow-500 flex items-start gap-2">
              <span class="flex-shrink-0" aria-hidden="true">
                ⚠️
              </span>
              <span>
                Compaction is irreversible. Consider creating a fork first if you might need the
                full context later.
              </span>
            </p>
          </div>

          {/* Error display */}
          {error() && (
            <div class="mt-4 p-3 rounded-md bg-destructive/10 border border-destructive/20">
              <p class="text-sm text-destructive">{error()}</p>
            </div>
          )}

          {/* Actions */}
          <div class="mt-6 flex justify-end gap-2">
            <Dialog.CloseButton
              class="rounded px-4 py-2 hover:bg-accent transition-colors"
              disabled={isCompacting()}
            >
              Cancel
            </Dialog.CloseButton>
            <button
              type="button"
              onClick={handleCompact}
              disabled={isCompacting() || messagesToSummarize() === 0}
              class="rounded bg-primary px-4 py-2 text-primary-foreground hover:bg-primary/90 disabled:opacity-50 disabled:cursor-not-allowed transition-colors"
            >
              {isCompacting() ? "Compacting..." : "Compact"}
            </button>
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog>
  );
};
