/**
 * Search store for in-chat message search functionality
 *
 * Provides reactive state management for searching messages including:
 * - Opening/closing search panel
 * - Searching through messages
 * - Navigating between matches
 */

import { createStore } from "solid-js/store";

/**
 * Represents a single search match within a message
 */
interface SearchMatch {
  /** Index of the message in the messages array */
  messageIndex: number;
  /** Start position of the match in the message content */
  startIndex: number;
  /** End position of the match in the message content */
  endIndex: number;
}

/**
 * Search store state shape
 */
interface SearchState {
  /** Whether the search panel is open */
  isOpen: boolean;
  /** Current search query */
  query: string;
  /** Array of all matches found */
  matches: SearchMatch[];
  /** Index of the currently selected match */
  currentMatchIndex: number;
}

const [state, setState] = createStore<SearchState>({
  isOpen: false,
  query: "",
  matches: [],
  currentMatchIndex: 0,
});

/**
 * Opens the search panel
 */
function openSearch(): void {
  setState("isOpen", true);
}

/**
 * Closes the search panel and resets search state
 */
function closeSearch(): void {
  setState({
    isOpen: false,
    query: "",
    matches: [],
    currentMatchIndex: 0,
  });
}

/**
 * Toggles the search panel open/closed
 */
function toggleSearch(): void {
  if (state.isOpen) {
    closeSearch();
  } else {
    openSearch();
  }
}

/**
 * Updates the search query
 */
function setQuery(query: string): void {
  setState("query", query);
}

/**
 * Updates the matches array and resets current match index
 */
function setMatches(matches: SearchMatch[]): void {
  setState("matches", matches);
  setState("currentMatchIndex", matches.length > 0 ? 0 : -1);
}

/**
 * Navigates to the next match (wraps around)
 */
function nextMatch(): void {
  const len = state.matches.length;
  if (len === 0) return;
  setState("currentMatchIndex", (state.currentMatchIndex + 1) % len);
}

/**
 * Navigates to the previous match (wraps around)
 */
function previousMatch(): void {
  const len = state.matches.length;
  if (len === 0) return;
  setState("currentMatchIndex", (state.currentMatchIndex - 1 + len) % len);
}

/**
 * Searches through messages for the given query
 * Case-insensitive search that finds all occurrences
 *
 * @param messages - Array of messages with content property
 * @param query - Search query string
 */
function searchMessages(messages: Array<{ content: string }>, query: string): void {
  setQuery(query);

  const trimmedQuery = query.trim();
  if (!trimmedQuery) {
    setMatches([]);
    return;
  }

  const newMatches: SearchMatch[] = [];
  const lowerQuery = trimmedQuery.toLowerCase();

  for (let msgIndex = 0; msgIndex < messages.length; msgIndex++) {
    const msg = messages[msgIndex];
    const content = (msg.content || "").toLowerCase();
    let startIndex = 0;

    while (startIndex < content.length) {
      const index = content.indexOf(lowerQuery, startIndex);
      if (index === -1) break;

      newMatches.push({
        messageIndex: msgIndex,
        startIndex: index,
        endIndex: index + trimmedQuery.length,
      });

      startIndex = index + 1;
    }
  }

  setMatches(newMatches);
}

/**
 * Gets the currently selected match or null if no match is selected
 */
function getCurrentMatch(): SearchMatch | null {
  if (state.matches.length === 0 || state.currentMatchIndex < 0) {
    return null;
  }
  return state.matches[state.currentMatchIndex] ?? null;
}

/**
 * Search store with reactive getters and actions
 */
export const searchStore = {
  // ========================================
  // Getters
  // ========================================

  /** Whether the search panel is currently open */
  get isOpen(): boolean {
    return state.isOpen;
  },

  /** Current search query */
  get query(): string {
    return state.query;
  },

  /** All matches found */
  get matches(): SearchMatch[] {
    return state.matches;
  },

  /** Index of the currently selected match */
  get currentMatchIndex(): number {
    return state.currentMatchIndex;
  },

  /** Total number of matches found */
  get totalMatches(): number {
    return state.matches.length;
  },

  /** Currently selected match or null */
  get currentMatch(): SearchMatch | null {
    return getCurrentMatch();
  },

  // ========================================
  // Actions
  // ========================================

  openSearch,
  closeSearch,
  toggleSearch,
  setQuery,
  searchMessages,
  nextMatch,
  previousMatch,
};

export type { SearchMatch, SearchState };
