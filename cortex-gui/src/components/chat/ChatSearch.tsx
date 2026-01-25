import { Component, createSignal, createEffect, onCleanup, Show } from "solid-js";

interface ChatSearchProps {
  isOpen: boolean;
  onClose: () => void;
  onSearch: (query: string) => void;
  onNext: () => void;
  onPrevious: () => void;
  currentMatch: number;
  totalMatches: number;
}

export const ChatSearch: Component<ChatSearchProps> = (props) => {
  const [query, setQuery] = createSignal("");
  let inputRef: HTMLInputElement | undefined;

  // Focus input when opened
  createEffect(() => {
    if (props.isOpen && inputRef) {
      inputRef.focus();
      inputRef.select();
    }
  });

  // Keyboard shortcuts
  const handleKeyDown = (e: KeyboardEvent) => {
    if (!props.isOpen) return;

    if (e.key === "Escape") {
      e.preventDefault();
      props.onClose();
    } else if (e.key === "Enter") {
      e.preventDefault();
      if (e.shiftKey) {
        props.onPrevious();
      } else {
        props.onNext();
      }
    } else if (e.key === "g" && (e.metaKey || e.ctrlKey)) {
      e.preventDefault();
      if (e.shiftKey) {
        props.onPrevious();
      } else {
        props.onNext();
      }
    }
  };

  createEffect(() => {
    if (props.isOpen) {
      document.addEventListener("keydown", handleKeyDown);
      onCleanup(() => document.removeEventListener("keydown", handleKeyDown));
    }
  });

  const handleInput = (value: string) => {
    setQuery(value);
    props.onSearch(value);
  };

  return (
    <Show when={props.isOpen}>
      <div class="chat-search fixed top-14 right-4 z-50 flex items-center gap-2 p-2 rounded-lg bg-[var(--bg-primary)] border border-[var(--border-color)] shadow-lg">
        <div class="relative">
          <input
            ref={inputRef}
            type="text"
            value={query()}
            onInput={(e) => handleInput(e.currentTarget.value)}
            placeholder="Search in chat..."
            class="w-64 px-3 py-1.5 pr-20 text-sm rounded bg-[var(--bg-secondary)] border border-[var(--border-color)] text-[var(--text-primary)] placeholder:text-[var(--text-tertiary)] focus:border-[var(--accent-color)] focus:outline-none"
          />
          <Show when={query().length > 0}>
            <span class="absolute right-2 top-1/2 -translate-y-1/2 text-xs text-[var(--text-secondary)]">
              {props.totalMatches > 0
                ? `${props.currentMatch}/${props.totalMatches}`
                : "No results"}
            </span>
          </Show>
        </div>

        <div class="flex items-center gap-1">
          <button
            onClick={() => props.onPrevious()}
            disabled={props.totalMatches === 0}
            class="p-1.5 rounded hover:bg-[var(--bg-hover)] text-[var(--text-secondary)] disabled:opacity-50 disabled:cursor-not-allowed"
            title="Previous match (Cmd+Shift+G)"
          >
            <svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
              <path
                stroke-linecap="round"
                stroke-linejoin="round"
                stroke-width="2"
                d="M5 15l7-7 7 7"
              />
            </svg>
          </button>
          <button
            onClick={() => props.onNext()}
            disabled={props.totalMatches === 0}
            class="p-1.5 rounded hover:bg-[var(--bg-hover)] text-[var(--text-secondary)] disabled:opacity-50 disabled:cursor-not-allowed"
            title="Next match (Cmd+G)"
          >
            <svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
              <path
                stroke-linecap="round"
                stroke-linejoin="round"
                stroke-width="2"
                d="M19 9l-7 7-7-7"
              />
            </svg>
          </button>
        </div>

        <button
          onClick={() => props.onClose()}
          class="p-1.5 rounded hover:bg-[var(--bg-hover)] text-[var(--text-secondary)]"
          title="Close (Esc)"
        >
          <svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path
              stroke-linecap="round"
              stroke-linejoin="round"
              stroke-width="2"
              d="M6 18L18 6M6 6l12 12"
            />
          </svg>
        </button>
      </div>
    </Show>
  );
};
