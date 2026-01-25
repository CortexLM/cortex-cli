import { type Component, createSignal, createMemo, Show } from "solid-js";
import type { MessageWithParts } from "../../lib/bindings";
import { MessageList } from "../chat/MessageList";
import { Composer } from "../chat/Composer";
import { ChatSearch } from "../chat/ChatSearch";
import { sessionStore } from "../../stores/sessionStore";
import { searchStore } from "../../stores/searchStore";

/**
 * MainPanel component that renders the chat interface.
 * Displays the message list and composer when a session is active,
 * or a placeholder when no session is selected.
 */
/**
 * Extracts text content from a MessageWithParts for search purposes
 */
function extractTextContent(message: MessageWithParts): string {
  const textParts = message.parts
    .filter((indexedPart) => indexedPart.part.type === "text")
    .map((indexedPart) => {
      if (indexedPart.part.type === "text") {
        return indexedPart.part.content;
      }
      return "";
    });

  return textParts.join("\n");
}

export const MainPanel: Component = () => {
  const [messages, setMessages] = createSignal<MessageWithParts[]>([]);
  const [isStreaming, setIsStreaming] = createSignal(false);
  const [streamingContent] = createSignal("");

  /**
   * Memoized searchable messages for ChatSearch integration
   */
  const searchableMessages = createMemo(() =>
    messages().map((msg) => ({ content: extractTextContent(msg) }))
  );

  /**
   * Creates a MessageWithParts object from content and role
   */
  const createMessage = (
    content: string,
    role: "user" | "assistant" | "system"
  ): MessageWithParts => {
    const activeSession = sessionStore.activeSession;
    const sessionId = activeSession?.session_id ?? "";
    const timestamp = Date.now();

    return {
      id: crypto.randomUUID(),
      session_id: sessionId,
      role,
      parts: [
        {
          id: crypto.randomUUID(),
          index: 0,
          part: {
            type: "text",
            content,
          },
        },
      ],
      created_at: timestamp,
    };
  };

  /**
   * Handles message submission from the composer.
   * Adds user message and placeholder assistant response.
   */
  const handleSubmit = (content: string): void => {
    const activeSession = sessionStore.activeSession;
    if (!activeSession) {
      return;
    }

    const userMessage = createMessage(content, "user");
    setMessages((prev) => [...prev, userMessage]);

    setIsStreaming(true);

    // Placeholder response - backend integration pending
    setTimeout(() => {
      const assistantMessage = createMessage(
        "This is a placeholder response. Backend integration pending.",
        "assistant"
      );
      setMessages((prev) => [...prev, assistantMessage]);
      setIsStreaming(false);
    }, 1000);
  };

  /**
   * Handles search query changes by searching through messages
   */
  const handleSearch = (query: string): void => {
    searchStore.searchMessages(searchableMessages(), query);
  };

  return (
    <main id="main-content" class="flex flex-1 flex-col overflow-hidden bg-background">
      <ChatSearch
        isOpen={searchStore.isOpen}
        onClose={() => searchStore.closeSearch()}
        onSearch={handleSearch}
        onNext={() => searchStore.nextMatch()}
        onPrevious={() => searchStore.previousMatch()}
        currentMatch={searchStore.currentMatchIndex + 1}
        totalMatches={searchStore.totalMatches}
      />
      <Show
        when={sessionStore.activeSession}
        fallback={
          <div class="flex flex-1 items-center justify-center text-muted-foreground">
            <div class="text-center">
              <p class="text-lg">No session selected</p>
              <p class="text-sm mt-2">Create or select a session to start chatting</p>
            </div>
          </div>
        }
      >
        <MessageList
          messages={messages()}
          isStreaming={isStreaming()}
          streamingContent={streamingContent()}
        />
        <Composer
          onSubmit={handleSubmit}
          disabled={isStreaming()}
          placeholder="Type a message... (Enter to send, Shift+Enter for new line)"
        />
      </Show>
    </main>
  );
};
