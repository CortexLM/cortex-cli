/**
 * UndoRedo component
 *
 * Control buttons for undo/redo functionality with keyboard shortcut support.
 * Provides visual feedback for action availability and descriptions.
 */

import { onMount, onCleanup, type Component } from "solid-js";

/**
 * Props for the UndoRedo component
 */
interface UndoRedoProps {
  /** Whether undo action is available */
  canUndo: boolean;
  /** Whether redo action is available */
  canRedo: boolean;
  /** Description of the undo action (optional) */
  undoDescription?: string;
  /** Description of the redo action (optional) */
  redoDescription?: string;
  /** Callback when undo is triggered */
  onUndo: () => void;
  /** Callback when redo is triggered */
  onRedo: () => void;
}

/**
 * UndoRedo provides undo/redo controls with keyboard shortcut integration.
 *
 * Features:
 * - Undo button (Cmd+Z / Ctrl+Z)
 * - Redo button (Cmd+Shift+Z / Ctrl+Shift+Z)
 * - Visual disabled state when actions unavailable
 * - Tooltip descriptions for pending actions
 * - Accessible keyboard navigation
 */
export const UndoRedo: Component<UndoRedoProps> = (props) => {
  /**
   * Handle keyboard shortcuts for undo/redo
   */
  onMount(() => {
    const handleKeyDown = (e: KeyboardEvent): void => {
      const isMod = e.metaKey || e.ctrlKey;

      if (!isMod || e.key.toLowerCase() !== "z") {
        return;
      }

      e.preventDefault();

      if (e.shiftKey) {
        // Cmd+Shift+Z: Redo
        if (props.canRedo) {
          props.onRedo();
        }
      } else {
        // Cmd+Z: Undo
        if (props.canUndo) {
          props.onUndo();
        }
      }
    };

    window.addEventListener("keydown", handleKeyDown);
    onCleanup(() => window.removeEventListener("keydown", handleKeyDown));
  });

  /**
   * Generate tooltip text for undo button
   */
  const undoTooltip = (): string => {
    if (!props.canUndo) {
      return "Nothing to undo";
    }
    const base = "Undo (Cmd+Z)";
    return props.undoDescription ? `${base}: ${props.undoDescription}` : base;
  };

  /**
   * Generate tooltip text for redo button
   */
  const redoTooltip = (): string => {
    if (!props.canRedo) {
      return "Nothing to redo";
    }
    const base = "Redo (Cmd+Shift+Z)";
    return props.redoDescription ? `${base}: ${props.redoDescription}` : base;
  };

  return (
    <div class="flex items-center gap-1" role="group" aria-label="Undo and redo controls">
      {/* Undo button */}
      <button
        type="button"
        onClick={() => props.onUndo()}
        disabled={!props.canUndo}
        class="rounded p-1.5 hover:bg-accent disabled:opacity-30 disabled:cursor-not-allowed transition-colors"
        title={undoTooltip()}
        aria-label={undoTooltip()}
      >
        <svg
          class="w-4 h-4"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="2"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
        >
          <path d="M3 10h10a5 5 0 0 1 5 5v2" />
          <path d="M3 10l4-4" />
          <path d="M3 10l4 4" />
        </svg>
      </button>

      {/* Redo button */}
      <button
        type="button"
        onClick={() => props.onRedo()}
        disabled={!props.canRedo}
        class="rounded p-1.5 hover:bg-accent disabled:opacity-30 disabled:cursor-not-allowed transition-colors"
        title={redoTooltip()}
        aria-label={redoTooltip()}
      >
        <svg
          class="w-4 h-4"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="2"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
        >
          <path d="M21 10H11a5 5 0 0 0-5 5v2" />
          <path d="M21 10l-4-4" />
          <path d="M21 10l-4 4" />
        </svg>
      </button>
    </div>
  );
};
