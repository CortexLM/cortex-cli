import { Component, Show, createEffect } from "solid-js";
import { notesStore } from "../../stores/notesStore";

interface NotesPanelProps {
  sessionId: string;
}

export const NotesPanel: Component<NotesPanelProps> = (props) => {
  createEffect(() => {
    notesStore.setSessionId(props.sessionId);
  });

  const formatLastSaved = () => {
    const ts = notesStore.lastSaved;
    if (!ts) return null;
    const date = new Date(ts);
    return date.toLocaleTimeString();
  };

  return (
    <div class="notes-panel flex flex-col h-full">
      <div class="flex items-center justify-between p-3 border-b border-[var(--border-color)]">
        <div class="flex items-center gap-2">
          <h3 class="text-sm font-medium text-[var(--text-primary)]">Notes</h3>
          <span class="text-xs px-1.5 py-0.5 rounded bg-[var(--bg-secondary)] text-[var(--text-secondary)]">
            @notes
          </span>
        </div>
        <div class="flex items-center gap-2 text-xs text-[var(--text-tertiary)]">
          <Show when={notesStore.isDirty}>
            <span class="text-yellow-400">Unsaved</span>
          </Show>
          <Show when={notesStore.lastSaved && !notesStore.isDirty}>
            <span>Saved {formatLastSaved()}</span>
          </Show>
        </div>
      </div>

      <div class="flex-1 p-3">
        <textarea
          value={notesStore.content}
          onInput={(e) => notesStore.updateContent(e.currentTarget.value)}
          placeholder="Write notes here... Use @notes in chat to share with the agent."
          class="w-full h-full resize-none bg-transparent text-sm text-[var(--text-primary)] placeholder:text-[var(--text-tertiary)] focus:outline-none"
          spellcheck={false}
        />
      </div>

      <div class="p-3 border-t border-[var(--border-color)] flex items-center justify-between">
        <span class="text-xs text-[var(--text-tertiary)]">{notesStore.content.length} chars</span>
        <Show when={notesStore.hasNotes}>
          <button
            onClick={() => notesStore.clearNotes()}
            class="text-xs text-[var(--text-secondary)] hover:text-red-400 transition-colors"
          >
            Clear
          </button>
        </Show>
      </div>
    </div>
  );
};
