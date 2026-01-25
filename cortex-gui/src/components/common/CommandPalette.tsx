import { Dialog } from "@kobalte/core";
import { createSignal, For, Show, onMount, onCleanup, type Component } from "solid-js";

/**
 * Represents a single command in the command palette
 */
export interface Command {
  /** Unique identifier for the command */
  id: string;
  /** Display label shown in the palette */
  label: string;
  /** Optional keyboard shortcut hint (e.g., "⌘S") */
  shortcut?: string;
  /** Function to execute when command is selected */
  action: () => void;
}

/**
 * Props for the CommandPalette component
 */
interface CommandPaletteProps {
  /** List of available commands */
  commands: Command[];
}

/**
 * CommandPalette provides a keyboard-driven command interface (Cmd+K / Ctrl+K).
 *
 * Features:
 * - Global keyboard shortcut (Cmd/Ctrl+K) to open
 * - Fuzzy search filtering by command label
 * - Keyboard shortcut hints for each command
 * - Automatic focus on search input when opened
 * - Click or Enter to execute commands
 */
export const CommandPalette: Component<CommandPaletteProps> = (props) => {
  const [open, setOpen] = createSignal(false);
  const [search, setSearch] = createSignal("");

  const filteredCommands = () => {
    const query = search().toLowerCase();
    if (!query) return props.commands;
    return props.commands.filter((cmd) => cmd.label.toLowerCase().includes(query));
  };

  // Register global keyboard shortcut
  onMount(() => {
    const handler = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key === "k") {
        e.preventDefault();
        setOpen(true);
      }
    };
    window.addEventListener("keydown", handler);
    onCleanup(() => window.removeEventListener("keydown", handler));
  });

  const executeCommand = (cmd: Command) => {
    cmd.action();
    setOpen(false);
    setSearch("");
  };

  const handleKeyDown = (e: KeyboardEvent, cmd: Command) => {
    if (e.key === "Enter") {
      executeCommand(cmd);
    }
  };

  return (
    <Dialog.Root open={open()} onOpenChange={setOpen}>
      <Dialog.Portal>
        <Dialog.Overlay class="fixed inset-0 bg-black/50 backdrop-blur-sm" />
        <Dialog.Content
          class="fixed left-1/2 top-1/4 w-full max-w-lg -translate-x-1/2 rounded-lg border border-border bg-card/95 backdrop-blur-sm shadow-2xl"
          aria-label="Command palette"
        >
          {/* Search input */}
          <div class="border-b border-border p-4">
            <input
              type="text"
              value={search()}
              onInput={(e) => setSearch(e.currentTarget.value)}
              placeholder="Type a command..."
              class="w-full bg-transparent text-lg outline-none placeholder:text-muted-foreground"
              autofocus
            />
          </div>

          {/* Command list */}
          <div class="max-h-80 overflow-auto p-2" role="listbox">
            <Show
              when={filteredCommands().length > 0}
              fallback={<div class="p-4 text-center text-muted-foreground">No commands found</div>}
            >
              <For each={filteredCommands()}>
                {(cmd) => (
                  <button
                    type="button"
                    class="flex w-full items-center justify-between rounded-md px-4 py-2 hover:bg-accent"
                    onClick={() => executeCommand(cmd)}
                    onKeyDown={(e) => handleKeyDown(e, cmd)}
                    role="option"
                    aria-selected="false"
                  >
                    <span>{cmd.label}</span>
                    {cmd.shortcut && (
                      <kbd class="rounded bg-muted px-2 py-0.5 text-xs text-muted-foreground">
                        {cmd.shortcut}
                      </kbd>
                    )}
                  </button>
                )}
              </For>
            </Show>
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
};
