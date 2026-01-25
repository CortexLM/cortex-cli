/**
 * ShortcutsHelp Component
 *
 * Modal dialog displaying all available keyboard shortcuts grouped by category.
 */

import { Component, For, Show } from "solid-js";
import { CONDUCTOR_SHORTCUTS } from "../../hooks/useKeyboardShortcuts";

interface ShortcutsHelpProps {
  isOpen: boolean;
  onClose: () => void;
}

type ShortcutDef = (typeof CONDUCTOR_SHORTCUTS)[number];

/**
 * Format a shortcut definition into a human-readable string with symbols.
 */
const formatShortcut = (shortcut: ShortcutDef): string => {
  const parts: string[] = [];
  if (shortcut.ctrl) parts.push("⌘");
  if (shortcut.shift) parts.push("⇧");
  if (shortcut.alt) parts.push("⌥");
  parts.push(shortcut.key.toUpperCase());
  return parts.join("");
};

/**
 * Group shortcuts by functional category.
 */
const groupShortcuts = (): Record<string, ShortcutDef[]> => {
  return {
    Session: CONDUCTOR_SHORTCUTS.filter(
      (s) =>
        (s.key === "n" && s.ctrl && !s.shift) ||
        (s.key === "w" && s.ctrl) ||
        (s.key === "t" && s.ctrl)
    ),
    Navigation: CONDUCTOR_SHORTCUTS.filter((s) => ["[", "]", "b", "k", "/"].includes(s.key)),
    "Git & PR": CONDUCTOR_SHORTCUTS.filter(
      (s) => ["d", "p", "r", "m", "o"].includes(s.key) && s.ctrl
    ),
    Editing: CONDUCTOR_SHORTCUTS.filter((s) => ["z", "f"].includes(s.key) && s.ctrl),
    Other: CONDUCTOR_SHORTCUTS.filter(
      (s) => s.key === "Escape" || (s.key === "t" && s.alt) || (s.key === "n" && s.ctrl && s.shift)
    ),
  };
};

export const ShortcutsHelp: Component<ShortcutsHelpProps> = (props) => {
  const handleBackdropClick = (): void => {
    props.onClose();
  };

  const handleDialogClick = (e: MouseEvent): void => {
    e.stopPropagation();
  };

  return (
    <Show when={props.isOpen}>
      <div
        class="fixed inset-0 z-50 flex items-center justify-center bg-black/50"
        onClick={handleBackdropClick}
      >
        <div
          class="w-full max-w-2xl max-h-[80vh] overflow-y-auto rounded-xl bg-[var(--bg-primary)] border border-[var(--border-color)] shadow-xl"
          onClick={handleDialogClick}
        >
          <div class="sticky top-0 flex items-center justify-between p-4 border-b border-[var(--border-color)] bg-[var(--bg-primary)]">
            <h2 class="text-lg font-semibold text-[var(--text-primary)]">Keyboard Shortcuts</h2>
            <button
              onClick={props.onClose}
              class="p-1 rounded hover:bg-[var(--bg-hover)] text-[var(--text-secondary)]"
              aria-label="Close shortcuts help"
            >
              <svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                <path
                  stroke-linecap="round"
                  stroke-linejoin="round"
                  stroke-width="2"
                  d="M6 18L18 6M6 6l12 12"
                />
              </svg>
            </button>
          </div>

          <div class="p-4 grid grid-cols-2 gap-6">
            <For each={Object.entries(groupShortcuts())}>
              {([group, shortcuts]) => (
                <div>
                  <h3 class="text-sm font-medium text-[var(--text-secondary)] mb-2">{group}</h3>
                  <div class="space-y-1">
                    <For each={shortcuts}>
                      {(shortcut) => (
                        <div class="flex items-center justify-between py-1.5">
                          <span class="text-sm text-[var(--text-primary)]">
                            {shortcut.description}
                          </span>
                          <kbd class="px-2 py-1 text-xs rounded bg-[var(--bg-secondary)] border border-[var(--border-color)] text-[var(--text-secondary)] font-mono">
                            {formatShortcut(shortcut)}
                          </kbd>
                        </div>
                      )}
                    </For>
                  </div>
                </div>
              )}
            </For>
          </div>

          <div class="p-4 border-t border-[var(--border-color)] text-center text-xs text-[var(--text-tertiary)]">
            Press{" "}
            <kbd class="px-1.5 py-0.5 rounded bg-[var(--bg-secondary)] border border-[var(--border-color)]">
              ⌘/
            </kbd>{" "}
            to toggle this help
          </div>
        </div>
      </div>
    </Show>
  );
};
