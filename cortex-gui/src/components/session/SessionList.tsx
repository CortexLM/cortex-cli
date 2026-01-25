/**
 * SessionList component
 *
 * Displays a list of available sessions with loading and empty states.
 * Provides a button to create new sessions.
 */

import { For, Show, type Component } from "solid-js";
import { sessionStore } from "../../stores/sessionStore";
import { SessionItem } from "./SessionItem";

interface SessionListProps {
  /** Callback triggered when user wants to create a new session */
  onNewSession: () => void;
}

/**
 * Session list component displaying all available sessions
 */
export const SessionList: Component<SessionListProps> = (props) => {
  return (
    <div class="flex flex-col h-full">
      {/* Header */}
      <div class="flex items-center justify-between p-4 border-b border-border">
        <h2 class="font-semibold">Sessions</h2>
        <button
          type="button"
          onClick={props.onNewSession}
          class="rounded-md bg-primary px-3 py-1 text-sm text-primary-foreground hover:bg-primary/90 transition-colors"
        >
          + New
        </button>
      </div>

      {/* List */}
      <div class="flex-1 overflow-y-auto">
        <Show
          when={!sessionStore.isLoading}
          fallback={<div class="p-4 text-center text-muted-foreground">Loading sessions...</div>}
        >
          <Show
            when={sessionStore.sessions.length > 0}
            fallback={
              <div class="p-4 text-center text-muted-foreground">
                No sessions yet. Create one to get started!
              </div>
            }
          >
            <For each={sessionStore.sessions}>
              {(session) => (
                <SessionItem
                  session={session}
                  isActive={session.session_id === sessionStore.activeSession?.session_id}
                  onClick={() => sessionStore.setActiveSession(session.session_id)}
                  onDelete={() => sessionStore.deleteSession(session.session_id)}
                />
              )}
            </For>
          </Show>
        </Show>

        {/* Error display */}
        <Show when={sessionStore.error}>
          <div class="p-4 text-sm text-destructive bg-destructive/10 border-t border-destructive/20">
            {sessionStore.error}
          </div>
        </Show>
      </div>
    </div>
  );
};
