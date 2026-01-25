import { For, type Component } from "solid-js";

/**
 * Represents a terminal tab instance
 */
export interface TerminalTabData {
  /** Unique identifier for the terminal */
  id: string;
  /** Display title for the tab */
  title: string;
}

/**
 * Props for the TerminalTabs component
 */
interface TerminalTabsProps {
  /** Array of terminal instances to display as tabs */
  terminals: TerminalTabData[];
  /** Currently active terminal ID */
  activeId: string;
  /** Callback when a tab is selected */
  onSelect: (id: string) => void;
  /** Callback when a tab close button is clicked */
  onClose: (id: string) => void;
  /** Callback when the add button is clicked */
  onAdd: () => void;
}

/**
 * Terminal tab bar SVG icons
 */
const TERMINAL_ICON = (
  <svg class="h-4 w-4" fill="none" stroke="currentColor" viewBox="0 0 24 24" aria-hidden="true">
    <path
      stroke-linecap="round"
      stroke-linejoin="round"
      stroke-width="2"
      d="M8 9l3 3-3 3m5 0h3M5 20h14a2 2 0 002-2V6a2 2 0 00-2-2H5a2 2 0 00-2 2v12a2 2 0 002 2z"
    />
  </svg>
);

const CLOSE_ICON = (
  <svg class="h-3 w-3" fill="none" stroke="currentColor" viewBox="0 0 24 24" aria-hidden="true">
    <path
      stroke-linecap="round"
      stroke-linejoin="round"
      stroke-width="2"
      d="M6 18L18 6M6 6l12 12"
    />
  </svg>
);

const ADD_ICON = (
  <svg class="h-4 w-4" fill="none" stroke="currentColor" viewBox="0 0 24 24" aria-hidden="true">
    <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 4v16m8-8H4" />
  </svg>
);

/**
 * TerminalTabs provides a tab bar for managing multiple terminal instances.
 * Supports selecting, closing, and adding new terminal tabs.
 */
export const TerminalTabs: Component<TerminalTabsProps> = (props) => {
  /**
   * Handles tab selection click
   */
  const handleTabClick = (id: string): void => {
    props.onSelect(id);
  };

  /**
   * Handles close button click, preventing event propagation to tab click
   */
  const handleCloseClick = (
    e: MouseEvent & { currentTarget: HTMLButtonElement },
    id: string
  ): void => {
    e.stopPropagation();
    props.onClose(id);
  };

  /**
   * Handles keyboard navigation for close button
   */
  const handleCloseKeyDown = (
    e: KeyboardEvent & { currentTarget: HTMLButtonElement },
    id: string
  ): void => {
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      e.stopPropagation();
      props.onClose(id);
    }
  };

  return (
    <div
      class="flex items-center border-b border-border bg-muted/50"
      role="tablist"
      aria-label="Terminal tabs"
    >
      <For each={props.terminals}>
        {(term) => {
          const isActive = () => term.id === props.activeId;
          const showCloseButton = () => props.terminals.length > 1;

          return (
            <button
              type="button"
              role="tab"
              aria-selected={isActive()}
              aria-controls={`terminal-panel-${term.id}`}
              id={`terminal-tab-${term.id}`}
              class={`flex items-center gap-2 px-3 py-2 text-sm transition-colors ${
                isActive()
                  ? "bg-background text-foreground border-b-2 border-primary"
                  : "text-muted-foreground hover:text-foreground hover:bg-muted"
              }`}
              onClick={() => handleTabClick(term.id)}
            >
              {TERMINAL_ICON}
              <span class="max-w-[120px] truncate">{term.title}</span>
              {showCloseButton() && (
                <button
                  type="button"
                  class="ml-1 rounded p-0.5 opacity-60 hover:opacity-100 hover:bg-accent transition-opacity"
                  onClick={(e) => handleCloseClick(e, term.id)}
                  onKeyDown={(e) => handleCloseKeyDown(e, term.id)}
                  aria-label={`Close ${term.title}`}
                  title={`Close ${term.title}`}
                >
                  {CLOSE_ICON}
                </button>
              )}
            </button>
          );
        }}
      </For>
      <button
        type="button"
        class="flex items-center justify-center px-3 py-2 text-muted-foreground hover:text-foreground hover:bg-muted transition-colors"
        onClick={() => props.onAdd()}
        aria-label="Add new terminal"
        title="Add new terminal"
      >
        {ADD_ICON}
      </button>
    </div>
  );
};
