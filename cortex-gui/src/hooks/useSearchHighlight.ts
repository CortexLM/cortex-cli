import { createSignal, createMemo } from "solid-js";

export interface SearchMatch {
  messageIndex: number;
  startIndex: number;
  endIndex: number;
}

export interface SearchState {
  query: string;
  matches: SearchMatch[];
  currentMatchIndex: number;
}

export function useSearchHighlight() {
  const [query, setQuery] = createSignal("");
  const [matches, setMatches] = createSignal<SearchMatch[]>([]);
  const [currentMatchIndex, setCurrentMatchIndex] = createSignal(0);

  const currentMatch = createMemo(() => {
    const m = matches();
    const i = currentMatchIndex();
    return m.length > 0 ? m[i] : null;
  });

  const search = (messages: Array<{ content: string }>, searchQuery: string) => {
    setQuery(searchQuery);

    if (!searchQuery.trim()) {
      setMatches([]);
      setCurrentMatchIndex(0);
      return;
    }

    const newMatches: SearchMatch[] = [];
    const lowerQuery = searchQuery.toLowerCase();

    messages.forEach((msg, msgIndex) => {
      const content = msg.content.toLowerCase();
      let startIndex = 0;

      while (true) {
        const index = content.indexOf(lowerQuery, startIndex);
        if (index === -1) break;

        newMatches.push({
          messageIndex: msgIndex,
          startIndex: index,
          endIndex: index + searchQuery.length,
        });

        startIndex = index + 1;
      }
    });

    setMatches(newMatches);
    setCurrentMatchIndex(newMatches.length > 0 ? 0 : -1);
  };

  const nextMatch = () => {
    const m = matches();
    if (m.length === 0) return;
    setCurrentMatchIndex((i) => (i + 1) % m.length);
  };

  const previousMatch = () => {
    const m = matches();
    if (m.length === 0) return;
    setCurrentMatchIndex((i) => (i - 1 + m.length) % m.length);
  };

  const clearSearch = () => {
    setQuery("");
    setMatches([]);
    setCurrentMatchIndex(0);
  };

  const highlightText = (
    text: string,
    messageIndex: number
  ): Array<{ text: string; highlighted: boolean }> => {
    const q = query();
    if (!q.trim()) {
      return [{ text, highlighted: false }];
    }

    const messageMatches = matches().filter((m) => m.messageIndex === messageIndex);
    if (messageMatches.length === 0) {
      return [{ text, highlighted: false }];
    }

    const result: Array<{ text: string; highlighted: boolean }> = [];
    let lastIndex = 0;

    // Sort matches by start index
    const sorted = [...messageMatches].sort((a, b) => a.startIndex - b.startIndex);

    for (const match of sorted) {
      // Add non-highlighted text before match
      if (match.startIndex > lastIndex) {
        result.push({
          text: text.slice(lastIndex, match.startIndex),
          highlighted: false,
        });
      }

      // Add highlighted match
      result.push({
        text: text.slice(match.startIndex, match.endIndex),
        highlighted: true,
      });

      lastIndex = match.endIndex;
    }

    // Add remaining text
    if (lastIndex < text.length) {
      result.push({
        text: text.slice(lastIndex),
        highlighted: false,
      });
    }

    return result;
  };

  return {
    query,
    matches,
    currentMatchIndex,
    currentMatch,
    totalMatches: createMemo(() => matches().length),
    search,
    nextMatch,
    previousMatch,
    clearSearch,
    highlightText,
  };
}
