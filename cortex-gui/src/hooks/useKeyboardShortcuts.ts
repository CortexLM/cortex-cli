/**
 * Keyboard Shortcuts Hook
 *
 * Provides a declarative way to register keyboard shortcuts with support for
 * modifier keys (Ctrl, Meta, Shift, Alt) and cross-platform compatibility.
 */

import { onMount, onCleanup } from "solid-js";

export interface Shortcut {
  key: string;
  ctrl?: boolean;
  meta?: boolean;
  shift?: boolean;
  alt?: boolean;
  action: () => void;
  description: string;
}

/**
 * Register keyboard shortcuts that are automatically cleaned up on component unmount.
 *
 * @param shortcuts - Array of shortcut definitions to register
 */
export function useKeyboardShortcuts(shortcuts: Shortcut[]): void {
  const handleKeyDown = (e: KeyboardEvent): void => {
    // Don't trigger shortcuts when typing in inputs
    const target = e.target as HTMLElement;
    if (target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.isContentEditable) {
      // Allow Escape in inputs
      if (e.key !== "Escape") {
        return;
      }
    }

    for (const shortcut of shortcuts) {
      const keyMatch = e.key.toLowerCase() === shortcut.key.toLowerCase();
      const shiftMatch = (shortcut.shift ?? false) === e.shiftKey;
      const altMatch = (shortcut.alt ?? false) === e.altKey;

      // For Mac, cmd key should work like ctrl
      let modifierMatch = true;
      if (shortcut.ctrl) {
        modifierMatch = e.ctrlKey || e.metaKey;
      } else if (shortcut.meta) {
        modifierMatch = e.metaKey;
      } else {
        // No modifier required - ensure neither ctrl nor meta is pressed
        modifierMatch = !e.ctrlKey && !e.metaKey;
      }

      if (keyMatch && modifierMatch && shiftMatch && altMatch) {
        e.preventDefault();
        shortcut.action();
        break;
      }
    }
  };

  onMount(() => {
    document.addEventListener("keydown", handleKeyDown);
  });

  onCleanup(() => {
    document.removeEventListener("keydown", handleKeyDown);
  });
}

/**
 * Predefined shortcuts matching Conductor application
 */
export const CONDUCTOR_SHORTCUTS: Omit<Shortcut, "action">[] = [
  { key: "n", ctrl: true, description: "New session" },
  { key: "n", ctrl: true, shift: true, description: "New session from..." },
  { key: "d", ctrl: true, description: "Open diff viewer" },
  { key: "o", ctrl: true, description: "Open in IDE" },
  { key: "p", ctrl: true, shift: true, description: "Create PR" },
  { key: "r", ctrl: true, shift: true, description: "Review" },
  { key: "m", ctrl: true, shift: true, description: "Merge" },
  { key: "f", ctrl: true, description: "Search in chat" },
  { key: "k", ctrl: true, description: "Command palette" },
  { key: "/", ctrl: true, description: "Show shortcuts" },
  { key: "Escape", description: "Cancel / Close" },
  { key: "[", description: "Toggle left sidebar" },
  { key: "]", description: "Toggle right sidebar" },
  { key: "t", alt: true, description: "Toggle plan mode" },
  { key: "z", ctrl: true, description: "Undo" },
  { key: "z", ctrl: true, shift: true, description: "Redo" },
  { key: "w", ctrl: true, description: "Close session" },
  { key: "b", ctrl: true, description: "Toggle sidebar" },
  { key: "t", ctrl: true, description: "New tab" },
];
